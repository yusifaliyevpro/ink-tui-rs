//! Turns the laid out tree into text: port of Ink's `renderer`, `render-node-to-output`, `output`,
//! `render-border` and `render-background`.
//!
//! Everything is drawn onto a grid of cells in document order. The result is byte for byte what Ink
//! prints, but text only goes through strings where nested styles or custom transforms need it.

use std::rc::Rc;

use yoga_layout::PhysicalEdge;

use super::{Dom, Node, NodeId, NodeKind, TextKind};
use crate::components::BoxProps;
use crate::style::{BorderStyle, FlexDirection, Overflow};
use crate::text::color::{Color, ColorLevel, Layer, Modifier, color_level, colorize};
use crate::text::styled::{Cell, StyleId, StyleTable};
use crate::text::unicode::js_trim_end;
use crate::text::width::widest_line;
use crate::text::wrap_text::wrap_text;

const MAX_TEXT_STYLES: usize = 16;
/// Yoga can make a box millions of cells wide when its siblings don't fit. Ink runs out of memory then.
const MAX_SIZE: i32 = 10_000;

/// One rendered frame.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub output: String,
    pub height: usize,
    /// New `<Static>` items, ending with a line break. Empty when there are none.
    pub static_output: String,
}

/// Draws frames, and keeps its buffers for the next one.
#[derive(Default)]
pub(crate) struct Renderer {
    styles: StyleTable,
    grid: Vec<Vec<Cell>>,
    /// The rows of the last frame with their text, which mostly stay the same.
    last_rows: Vec<(Vec<Cell>, String)>,
    /// What plain text looks like in the styles that were used last. Most apps only have a few.
    text_styles: Vec<(TextKind, StyleId)>,
    /// What `last_rows` and `text_styles` belong to.
    last_generation: u32,
    last_color_level: Option<ColorLevel>,
    /// Draws everything from scratch, to check the frames of another renderer.
    is_reference: bool,
    line: Vec<Cell>,
    text: Vec<Cell>,
}

thread_local! {
    static CHECKS_FRAMES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For tests: panic when reusing parts of the last frame leads to another result than drawing all of it.
pub fn check_frames() {
    CHECKS_FRAMES.set(true);
}

/// The finished lines of a text node, and everything they depend on besides its props.
pub(super) struct Drawn {
    /// Replaced when the content changes.
    text: Rc<str>,
    color_level: ColorLevel,
    max_width: f32,
    generation: u32,
    lines: Lines,
}

/// Lines of finished cells.
struct Lines {
    cells: Vec<Cell>,
    /// Where all but the last one end in `cells`.
    breaks: Vec<usize>,
    /// Of the widest line.
    width: i32,
}

impl Drawn {
    /// Whether all of it is visible, so that there is nothing to cut off.
    fn fits(&self, Position { x, clip, .. }: Position) -> bool {
        clip.x.is_none_or(|(x1, x2)| x >= x1 && x + self.lines.width <= x2)
    }
}

/// The visible part of the grid. Unset sides are not limited.
#[derive(Clone, Copy, Default)]
struct Clip {
    x: Option<(i32, i32)>,
    y: Option<(i32, i32)>,
}

impl Clip {
    /// Content of nested boxes is only visible where all of them are.
    fn intersect(self, inner: Self) -> Self {
        let narrow = |outer: Option<(i32, i32)>, inner: Option<(i32, i32)>| match (outer, inner) {
            (Some((a1, a2)), Some((b1, b2))) => Some((a1.max(b1), a2.min(b2))),
            (outer, inner) => outer.or(inner),
        };
        Self { x: narrow(self.x, inner.x), y: narrow(self.y, inner.y) }
    }

    fn is_empty(self) -> bool {
        self.x.is_some_and(|(x1, x2)| x1 >= x2) || self.y.is_some_and(|(y1, y2)| y1 >= y2)
    }
}

#[derive(Clone, Copy)]
struct Position {
    x: i32,
    y: i32,
    clip: Clip,
    skips_static: bool,
}

impl Renderer {
    pub fn render(&mut self, dom: &Dom, is_screen_reader_enabled: bool) -> Frame {
        let frame = self.render_frame(dom, is_screen_reader_enabled);
        if CHECKS_FRAMES.get() {
            let mut reference = Self { is_reference: true, ..Self::default() };
            assert_eq!(frame, reference.render_frame(dom, is_screen_reader_enabled));
        }
        frame
    }

    fn render_frame(&mut self, dom: &Dom, is_screen_reader_enabled: bool) -> Frame {
        let static_node = dom.static_node.filter(|&node| is_displayed_with_parents(dom, node));
        if is_screen_reader_enabled {
            let output = screen_reader_output(dom, dom.root, None, true);
            let height = if output.is_empty() { 0 } else { output.split('\n').count() };
            let mut static_output =
                static_node.map(|node| screen_reader_output(dom, node, None, false)).unwrap_or_default();
            if !static_output.is_empty() {
                static_output.push('\n');
            }
            return Frame { output, height, static_output };
        }

        self.styles.recycle();
        let color_level = Some(color_level());
        if self.last_generation != self.styles.generation() || self.last_color_level != color_level {
            self.last_generation = self.styles.generation();
            self.last_color_level = color_level;
            self.last_rows.clear();
            self.text_styles.clear();
        }
        let Some(layout) = dom.layout(dom.root) else { return Frame::default() };
        let height = layout.height() as usize;
        let output = self.draw(dom, dom.root, layout.width() as usize, height, true);

        let mut static_output = String::new();
        if let Some((node, layout)) = static_node.and_then(|node| Some((node, dom.layout(node)?))) {
            let width = layout.left() + layout.width() + layout.margin(PhysicalEdge::Right);
            let height = layout.top() + layout.height() + layout.margin(PhysicalEdge::Bottom);
            if height > 0.0 {
                static_output = self.draw(dom, node, width as usize, height as usize, false);
                // The frame continues on the line below.
                static_output.push('\n');
            }
        }
        Frame { output, height, static_output }
    }

    fn draw(&mut self, dom: &Dom, node: NodeId, width: usize, height: usize, skips_static: bool) -> String {
        self.grid.resize_with(height, Vec::new);
        for row in &mut self.grid {
            row.clear();
            row.resize(width, Cell::BLANK);
        }
        self.draw_node(dom, node, Position { x: 0, y: 0, clip: Clip::default(), skips_static });

        self.last_rows.resize_with(height.max(self.last_rows.len()), Default::default);
        let mut out = String::with_capacity(width * height);
        for (index, (row, (last_row, text))) in self.grid.iter_mut().zip(&mut self.last_rows).enumerate() {
            if index > 0 {
                out.push('\n');
            }
            if !Cell::are_equal(row, last_row) {
                text.clear();
                // Unstyled spaces at the end would only be trimmed again.
                let len = row.iter().rposition(|cell| *cell != Cell::BLANK).map_or(0, |last| last + 1);
                self.styles.write(row[..len].iter().copied().filter(|cell| !cell.is_hole()), text);
                text.truncate(js_trim_end(text).len());
                std::mem::swap(row, last_row);
            }
            out.push_str(text);
        }
        out
    }

    fn draw_node(&mut self, dom: &Dom, id: NodeId, position: Position) {
        let node = dom.node(id);
        if (position.skips_static && node.is_static()) || !dom.is_displayed(id) {
            return;
        }
        let Some(layout) = dom.layout(id) else { return };
        let mut position = Position {
            x: position.x + layout.left() as i32,
            y: position.y + layout.top() as i32,
            ..position
        };
        if position.x > MAX_SIZE || position.y > self.grid.len() as i32 + MAX_SIZE {
            return;
        }
        let (width, height) = (layout.width() as i32, layout.height() as i32);
        let (width, height) = (width.min(MAX_SIZE), height.min(self.grid.len() as i32 + MAX_SIZE));

        match &node.kind {
            NodeKind::Text { props, .. } => {
                let text = dom.squash(node);
                if text.is_empty() {
                    return;
                }
                let max_width = layout.width()
                    - layout.padding(PhysicalEdge::Left)
                    - layout.padding(PhysicalEdge::Right)
                    - layout.border(PhysicalEdge::Left)
                    - layout.border(PhysicalEdge::Right);
                let wrap = |text: Rc<str>| {
                    if widest_line(&text) as f32 > max_width {
                        wrap_text(&text, f64::from(max_width), props.wrap())
                    } else {
                        text
                    }
                };
                // A transform may return something else every time.
                if self.is_reference || matches!(props, TextKind::Transform(Some(_))) {
                    self.draw_text(position, &wrap(text), Some(props));
                    return;
                }
                let mut drawn = node.drawn.borrow_mut();
                let color_level = color_level();
                let is_same = |drawn: &&mut std::boxed::Box<Drawn>| {
                    Rc::ptr_eq(&drawn.text, &text)
                        && drawn.color_level == color_level
                        && drawn.max_width == max_width
                        && drawn.generation == self.styles.generation()
                };
                let drawn = match drawn.as_mut().filter(is_same) {
                    Some(drawn) => drawn,
                    None => {
                        let lines = self.finish_text(&wrap(Rc::clone(&text)), props);
                        let generation = self.styles.generation();
                        let text = Rc::clone(&text);
                        drawn.insert(std::boxed::Box::new(Drawn {
                            text,
                            color_level,
                            max_width,
                            generation,
                            lines,
                        }))
                    }
                };
                if drawn.fits(position) {
                    self.draw_finished(position, drawn);
                } else {
                    self.draw_text(position, &wrap(text), Some(props));
                }
                return;
            }
            NodeKind::Raw(_) => return,
            NodeKind::Box { props } => {
                self.draw_background(position, props, width, height);
                self.draw_border(position, props, width, height);

                let style = &props.style;
                let is_clipped =
                    |axis: Option<Overflow>| axis.or(style.overflow).unwrap_or_default() == Overflow::Hidden;
                let inside = |start: i32, size: i32, before: PhysicalEdge, after: PhysicalEdge| {
                    (start + layout.border(before) as i32, start + size - layout.border(after) as i32)
                };
                let own = Clip {
                    x: is_clipped(style.overflow_x)
                        .then(|| inside(position.x, width, PhysicalEdge::Left, PhysicalEdge::Right)),
                    y: is_clipped(style.overflow_y)
                        .then(|| inside(position.y, height, PhysicalEdge::Top, PhysicalEdge::Bottom)),
                };
                position.clip = position.clip.intersect(own);
                position.x -= whole_cells(style.content_offset_x);
                position.y -= whole_cells(style.content_offset_y);
            }
            NodeKind::Root => {}
        }
        for &child in &node.children {
            self.draw_node(dom, child, position);
        }
    }

    fn draw_background(&mut self, position: Position, props: &BoxProps, width: i32, height: i32) {
        let style = &props.style;
        let Some(color) = style.background_color.filter(|color| *color != Color::Unset) else { return };
        let edge =
            |is_shown: Option<bool>| i32::from(style.border_style.is_some() && is_shown != Some(false));
        let (left, top) = (edge(style.border_left), edge(style.border_top));
        let width = width - left - edge(style.border_right);
        let height = height - top - edge(style.border_bottom);
        if width <= 0 || height <= 0 {
            return;
        }
        let line = colorize(&" ".repeat(width as usize), color, Layer::Background).into_owned();
        let position = Position { x: position.x + left, y: position.y + top, ..position };
        self.draw_rows(position, height, &line);
    }

    fn draw_border(&mut self, position: Position, props: &BoxProps, width: i32, height: i32) {
        let style = &props.style;
        let Some(chars) = style.border_style.as_ref().map(BorderStyle::chars) else { return };
        let is_shown = |side: Option<bool>| side != Some(false);
        let (left, right) = (is_shown(style.border_left), is_shown(style.border_right));
        let (top, bottom) = (is_shown(style.border_top), is_shown(style.border_bottom));

        let paint = |text: &str, color: Option<Color>, background: Option<Color>, dim: Option<bool>| {
            let color = color.or(style.border_color).unwrap_or_default();
            let background = background.or(style.border_background_color).unwrap_or_default();
            let text = colorize(text, color, Layer::Foreground);
            let text = colorize(&text, background, Layer::Background).into_owned();
            if dim.or(style.border_dim_color).unwrap_or(false) {
                Modifier::Dim.apply(&text).into_owned()
            } else {
                text
            }
        };
        let inner_width = (width - i32::from(left) - i32::from(right)).max(0) as usize;
        let horizontal = |start: &str, middle: &str, end: &str| {
            format!(
                "{}{}{}",
                if left { start } else { "" },
                middle.repeat(inner_width),
                if right { end } else { "" }
            )
        };

        if top {
            let line = horizontal(chars.top_left, chars.top, chars.top_right);
            let line = paint(
                &line,
                style.border_top_color,
                style.border_top_background_color,
                style.border_top_dim_color,
            );
            self.draw_text(position, &line, None);
        }
        let rows = height - i32::from(top) - i32::from(bottom);
        for (is_shown, x, char, color, background, dim) in [
            (
                left,
                position.x,
                chars.left,
                style.border_left_color,
                style.border_left_background_color,
                style.border_left_dim_color,
            ),
            (
                right,
                position.x + width - 1,
                chars.right,
                style.border_right_color,
                style.border_right_background_color,
                style.border_right_dim_color,
            ),
        ] {
            if is_shown {
                let char = paint(char, color, background, dim);
                self.draw_rows(Position { x, y: position.y + i32::from(top), ..position }, rows, &char);
            }
        }
        if bottom {
            let line = horizontal(chars.bottom_left, chars.bottom, chars.bottom_right);
            let line = paint(
                &line,
                style.border_bottom_color,
                style.border_bottom_background_color,
                style.border_bottom_dim_color,
            );
            self.draw_text(Position { y: position.y + height - 1, ..position }, &line, None);
        }
    }

    /// Draw the same single line on several rows.
    fn draw_rows(&mut self, position: Position, rows: i32, line: &str) {
        let mut cells = std::mem::take(&mut self.text);
        cells.clear();
        self.parse(line, &mut cells);
        if cells.iter().any(|cell| cell.is_newline()) {
            for row in 0..rows {
                self.draw_text(Position { y: position.y + row, ..position }, line, None);
            }
        } else if !cells.is_empty() && !position.clip.is_empty() {
            let clip = position.clip;
            let is_outside = clip
                .x
                .is_some_and(|(x1, x2)| position.x > x2 || position.x + (widest_line(line) as i32) < x1);
            let (mut first, mut end) = (position.y.max(0), (position.y + rows).min(self.grid.len() as i32));
            if let Some((y1, y2)) = clip.y {
                (first, end) = (first.max(y1), end.min(y2));
            }
            if !is_outside && first < end {
                // Every row gets the same cells, so they only have to be prepared once.
                let mut prepared = std::mem::take(&mut self.line);
                let x = self.prepare_line(position.x, clip, &cells, None, 0, &mut prepared);
                if !prepared.is_empty() {
                    for row in &mut self.grid[first as usize..end as usize] {
                        write_cells(row, x, &prepared);
                    }
                }
                self.line = prepared;
            }
        }
        self.text = cells;
    }

    /// Get the lines of a text ready to be put on the grid.
    fn finish_text(&mut self, text: &str, style: &TextKind) -> Lines {
        let mut lines = Lines { cells: Vec::with_capacity(text.len()), breaks: Vec::new(), width: 0 };
        let mut parsed = std::mem::take(&mut self.text);
        parsed.clear();
        self.parse(text, &mut parsed);
        for (index, line) in parsed.split(|cell| cell.is_newline()).enumerate() {
            if index > 0 {
                lines.breaks.push(lines.cells.len());
            }
            let mut cells = std::mem::take(&mut self.line);
            cells.clear();
            cells.extend_from_slice(line);
            self.settle(&mut cells);
            lines.width = lines.width.max(cells.iter().map(|cell| cell.width()).sum());
            if style.has_effect() {
                self.apply_style(&mut cells, style, index);
            }
            lines.cells.extend_from_slice(&cells);
            self.line = cells;
        }
        self.text = parsed;
        lines
    }

    fn draw_finished(&mut self, Position { x, y, clip, .. }: Position, drawn: &Drawn) {
        if clip.is_empty() {
            return;
        }
        let Lines { cells, breaks, .. } = &drawn.lines;
        let mut start = 0;
        for (row, end) in (y..).zip(breaks.iter().copied().chain([cells.len()])) {
            let is_visible = clip.y.is_none_or(|(y1, y2)| (y1..y2).contains(&row));
            if let Some(row) = usize::try_from(row).ok().and_then(|row| self.grid.get_mut(row))
                && is_visible
                && start < end
            {
                write_cells(row, x, &cells[start..end]);
            }
            start = end;
        }
    }

    /// Draw text with its top left corner at a position. `style` is applied to each visible line.
    fn draw_text(&mut self, position: Position, text: &str, style: Option<&TextKind>) {
        if text.is_empty() || position.clip.is_empty() {
            return;
        }
        let mut cells = std::mem::take(&mut self.text);
        cells.clear();
        self.parse(text, &mut cells);

        let line_count = cells.iter().filter(|cell| cell.is_newline()).count() + 1;
        self.draw_cells(position, &cells, line_count, text, style);
        self.text = cells;
    }

    /// Draw what `text` was parsed into.
    fn draw_cells(
        &mut self,
        Position { x, y, clip, .. }: Position,
        cells: &[Cell],
        line_count: usize,
        text: &str,
        style: Option<&TextKind>,
    ) {
        let is_outside = clip.x.is_some_and(|(x1, x2)| x > x2 || x + (widest_line(text) as i32) < x1)
            || clip.y.is_some_and(|(y1, y2)| y > y2 || y + (line_count as i32) < y1);
        if !is_outside {
            for (index, line) in cells.split(|cell| cell.is_newline()).enumerate() {
                let row = y + index as i32;
                let is_visible = clip.y.is_none_or(|(y1, y2)| (y1..y2).contains(&row));
                if is_visible && row >= 0 && (row as usize) < self.grid.len() {
                    self.draw_line(x, row as usize, clip, line, style, index);
                }
            }
        }
    }

    fn parse(&mut self, text: &str, cells: &mut Vec<Cell>) {
        self.styles.parse(text, cells);
        // Invisible characters on their own don't get a cell.
        cells.retain(|cell| !cell.is_ignorable());
    }

    fn draw_line(
        &mut self,
        x: i32,
        row: usize,
        clip: Clip,
        line: &[Cell],
        style: Option<&TextKind>,
        index: usize,
    ) {
        let mut cells = std::mem::take(&mut self.line);
        let x = self.prepare_line(x, clip, line, style, index, &mut cells);
        if !cells.is_empty() {
            write_cells(&mut self.grid[row], x, &cells);
        }
        self.line = cells;
    }

    /// Get the visible part of a line ready to be put on the grid. Returns the column it starts at.
    fn prepare_line(
        &mut self,
        mut x: i32,
        clip: Clip,
        line: &[Cell],
        style: Option<&TextKind>,
        index: usize,
        cells: &mut Vec<Cell>,
    ) -> i32 {
        cells.clear();
        cells.extend_from_slice(line);
        self.settle(cells);

        if let Some((x1, x2)) = clip.x {
            let width: i32 = cells.iter().map(|cell| cell.width()).sum();
            let from = (x1 - x).max(0);
            let to = if x + width > x2 { x2 - x } else { width };
            if from > 0 || to < width {
                slice_columns(cells, from, to);
                self.settle(cells);
            }
            x = x.max(x1);
        }
        if let Some(style) = style.filter(|style| style.has_effect()) {
            self.apply_style(cells, style, index);
        }
        x
    }

    /// Give the cells the styles they have after being printed and parsed again, which can order
    /// the codes of a style differently.
    fn settle(&mut self, cells: &mut Vec<Cell>) {
        if cells.iter().any(|cell| cell.width() == 0) {
            // Characters without a width can merge with their neighbours.
            let mut text = String::new();
            self.styles.write(cells.iter().copied(), &mut text);
            cells.clear();
            self.parse(&text, cells);
        } else {
            self.styles.settle(cells);
        }
    }

    /// The style that every cell of plain text gets.
    fn text_style(&mut self, style: &TextKind) -> StyleId {
        if let Some((_, id)) = self.text_styles.iter().find(|(known, _)| known == style) {
            return *id;
        }
        let mut parsed = Vec::with_capacity(1);
        self.styles.parse(&style.apply("x", 0), &mut parsed);
        let id = parsed.first().map_or_else(StyleId::default, |cell| cell.style());
        if self.text_styles.len() == MAX_TEXT_STYLES {
            self.text_styles.clear();
        }
        self.text_styles.push((style.clone(), id));
        id
    }

    fn apply_style(&mut self, cells: &mut Vec<Cell>, style: &TextKind, index: usize) {
        let is_plain = cells.iter().all(|cell| cell.is_unstyled() && cell.width() > 0);
        if is_plain && matches!(style, TextKind::Styled { .. }) {
            let style = self.text_style(style);
            cells.iter_mut().for_each(|cell| cell.set_style(style));
            return;
        }
        let mut text = String::new();
        self.styles.write(cells.iter().copied(), &mut text);
        let styled = style.apply(&text, index);
        cells.clear();
        self.parse(&styled, cells);
    }
}

/// Offsets end up as cell positions, so fractions are cut off.
fn whole_cells(offset: Option<f32>) -> i32 {
    offset.filter(|offset| offset.is_finite()).map_or(0, |offset| offset.trunc() as i32)
}

/// Keep the columns `from..to`. A wide character that is only half inside becomes a space.
fn slice_columns(cells: &mut Vec<Cell>, from: i32, to: i32) {
    if from >= to {
        cells.clear();
        return;
    }
    let mut column = 0;
    let mut is_done = false;
    cells.retain_mut(|cell| {
        let width = cell.width();
        let start = column;
        column += width;
        if is_done || column <= from {
            return false;
        }
        if start >= to {
            is_done = true;
            return false;
        }
        if width > 1 && (start < from || column > to) {
            *cell = cell.blanked();
        }
        true
    });
}

/// Put cells into a row, repairing wide characters that are partly covered.
fn write_cells(row: &mut Vec<Cell>, x: i32, cells: &[Cell]) {
    let at = |x: i32| usize::try_from(x).ok();
    let is_continuation =
        |row: &[Cell], x: i32| at(x).and_then(|x| row.get(x)).is_some_and(|cell| cell.is_continuation());
    if x > 0
        && is_continuation(row, x)
        && let Some(before) = at(x - 1).and_then(|x| row.get_mut(x)).filter(|cell| cell.width() > 1)
    {
        *before = before.blanked();
    }

    // Nearly always, there are only ordinary characters and enough room for them.
    let end = x + cells.len() as i32;
    if x >= 0
        && end as usize <= row.len()
        && !is_continuation(row, end)
        && cells.iter().all(|cell| cell.width() == 1)
    {
        row[x as usize..end as usize].copy_from_slice(cells);
        return;
    }

    let set = |row: &mut Vec<Cell>, x: i32, cell: Cell| {
        if let Some(x) = at(x) {
            // Text can stick out of the grid when nothing clips it.
            if x >= row.len() {
                row.resize(x + 1, Cell::HOLE);
            }
            row[x] = cell;
        }
    };
    let mut offset = x;
    for &cell in cells {
        set(row, offset, cell);
        let width = cell.width().max(1);
        for covered in 1..width {
            // The first half is outside of the grid, so the second half shows as a space.
            let filler = if offset < 0 { cell.blanked() } else { cell.continuation() };
            set(row, offset + covered, filler);
        }
        offset += width;
    }
    if is_continuation(row, offset)
        && let Some(after) = at(offset).and_then(|x| row.get_mut(x))
    {
        *after = after.blanked();
    }
}

fn is_displayed_with_parents(dom: &Dom, node: NodeId) -> bool {
    let mut next = Some(node);
    while let Some(node) = next {
        if !dom.is_displayed(node) {
            return false;
        }
        next = dom.node(node).parent;
    }
    true
}

/// The content as a screen reader should read it: text in reading order, with roles and states.
fn screen_reader_output(dom: &Dom, id: NodeId, parent: Option<&BoxProps>, skips_static: bool) -> String {
    let node: &Node = dom.node(id);
    if (skips_static && node.is_static()) || (node.layout.is_some() && !dom.is_displayed(id)) {
        return String::new();
    }
    let props: Option<&Rc<BoxProps>> = match &node.kind {
        NodeKind::Text { .. } => return dom.squash(node).to_string(),
        NodeKind::Raw(_) => return String::new(),
        NodeKind::Box { props } => Some(props),
        NodeKind::Root => None,
    };

    // The root lays out in a row, but reads like a column.
    let direction = props.map(|props| props.style.flex_direction.unwrap_or_default());
    let is_reversed = matches!(direction, Some(FlexDirection::RowReverse | FlexDirection::ColumnReverse));
    let separator = match direction {
        Some(FlexDirection::Row | FlexDirection::RowReverse) => " ",
        _ => "\n",
    };
    let mut parts: Vec<String> = node
        .children
        .iter()
        .map(|&child| screen_reader_output(dom, child, props.map(|props| &**props), skips_static))
        .filter(|part| !part.is_empty())
        .collect();
    if is_reversed {
        parts.reverse();
    }
    let mut output = parts.join(separator);

    let Some(props) = props else { return output };
    let state = props.aria.state;
    let states: Vec<&str> = [
        (state.busy, "busy"),
        (state.checked, "checked"),
        (state.disabled, "disabled"),
        (state.expanded, "expanded"),
        (state.multiline, "multiline"),
        (state.multiselectable, "multiselectable"),
        (state.readonly, "readonly"),
        (state.required, "required"),
        (state.selected, "selected"),
    ]
    .into_iter()
    .filter_map(|(is_set, name)| is_set.then_some(name))
    .collect();
    if !states.is_empty() {
        output = format!("({}) {output}", states.join(", "));
    }
    if let Some(role) = props.aria.role
        && parent.is_none_or(|parent| parent.aria.role != Some(role))
    {
        output = format!("{}: {output}", role.as_str());
    }
    output
}
