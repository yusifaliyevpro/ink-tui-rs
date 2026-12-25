//! Styled terminal cells: port of `@alcalzone/ansi-tokenize` 0.3 with interned styles.
//!
//! A [`StyleTable`] turns styled strings into [`Cell`]s and back. Styles are interned, so comparing
//! two cells' styles is an integer comparison and the codes between two styles are computed once.

use std::rc::Rc;

use super::cache::FastMap;
use super::unicode::{east_asian_width, first_alone, first_grapheme, is_ignorable};
use super::width::grapheme_width;
use super::{BEL, ESC, c1_at, char_len};

/// Styles are recomputed from scratch once this many have been interned.
const MAX_STYLES: usize = 4096;

/// What turns a style off again.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum End {
    Sgr(u8),
    LinkBel,
    LinkSt,
    LinkC1St,
}

impl End {
    fn as_str(self) -> &'static str {
        match self {
            Self::Sgr(22) => "\x1b[22m",
            Self::Sgr(23) => "\x1b[23m",
            Self::Sgr(24) => "\x1b[24m",
            Self::Sgr(27) => "\x1b[27m",
            Self::Sgr(28) => "\x1b[28m",
            Self::Sgr(29) => "\x1b[29m",
            Self::Sgr(39) => "\x1b[39m",
            Self::Sgr(49) => "\x1b[49m",
            Self::Sgr(55) => "\x1b[55m",
            Self::Sgr(59) => "\x1b[59m",
            Self::Sgr(_) => "\x1b[0m",
            Self::LinkBel => "\x1b]8;;\x07",
            Self::LinkSt => "\x1b]8;;\x1b\\",
            Self::LinkC1St => "\x1b]8;;\u{9c}",
        }
    }

    /// Closing codes for links differ only in their terminator, and any of them ends a link.
    fn normalized(self) -> Self {
        match self {
            Self::LinkSt | Self::LinkC1St => Self::LinkBel,
            other => other,
        }
    }

    /// The end code that `code` itself is, if it is one.
    fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "\x1b[0m" => Self::Sgr(0),
            "\x1b[22m" => Self::Sgr(22),
            "\x1b[23m" => Self::Sgr(23),
            "\x1b[24m" => Self::Sgr(24),
            "\x1b[27m" => Self::Sgr(27),
            "\x1b[28m" => Self::Sgr(28),
            "\x1b[29m" => Self::Sgr(29),
            "\x1b[39m" => Self::Sgr(39),
            "\x1b[49m" => Self::Sgr(49),
            "\x1b[55m" => Self::Sgr(55),
            "\x1b[59m" => Self::Sgr(59),
            "\x1b]8;;\x07" => Self::LinkBel,
            "\x1b]8;;\x1b\\" => Self::LinkSt,
            "\x1b]8;;\u{9c}" => Self::LinkC1St,
            _ => return None,
        })
    }

    /// The end code that undoes the start code `code`.
    fn of(code: &str) -> Self {
        if code.starts_with("\x1b]8;") {
            return if code.ends_with("\x1b\\") {
                Self::LinkSt
            } else if code.ends_with('\u{9c}') {
                Self::LinkC1St
            } else {
                Self::LinkBel
            };
        }
        let body = &code[2..];
        if body.starts_with("38") {
            return Self::Sgr(39);
        }
        if body.starts_with("48") {
            return Self::Sgr(49);
        }
        if body.starts_with("58") {
            return Self::Sgr(59);
        }
        let digits = body.bytes().take_while(u8::is_ascii_digit).count();
        Self::Sgr(match body[..digits].parse::<u32>() {
            Ok(1 | 2) => 22,
            Ok(3) => 23,
            Ok(4) => 24,
            Ok(7) => 27,
            Ok(8) => 28,
            Ok(9) => 29,
            Ok(53) => 55,
            Ok(30..=37 | 90..=97) => 39,
            Ok(40..=47 | 100..=107) => 49,
            _ => 0,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Code {
    start: Rc<str>,
    end: End,
}

impl Code {
    /// Bold and dim share the end code 22 but can be active together.
    fn is_intensity(&self) -> bool {
        matches!(&*self.start, "\x1b[1m" | "\x1b[2m")
    }
}

/// An interned list of active codes. Zero means unstyled.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct StyleId(u32);

/// A character on screen: the code point if there is only one, or else an index into the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Glyph(u32);

impl Glyph {
    /// Set for an index. Code points are far below.
    const INTERNED: u32 = 1 << 31;
    /// Marks the columns that a wide character covers after its first one.
    const CONTINUATION: Self = Self(Self::INTERNED - 1);
    const HOLE: Self = Self(Self::INTERNED - 2);
}

/// One character on screen with its style. Rows are compared and filled all the time, so it is small.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    glyph: Glyph,
    /// From the lowest bit: the style, the width, and whether the character is ignorable.
    look: u32,
}

impl Cell {
    const WIDTH: u32 = 23;
    const STYLE: u32 = (1 << Self::WIDTH) - 1;
    const IGNORABLE: u32 = 1 << 31;

    pub const BLANK: Self = Self { glyph: Glyph(b' ' as u32), look: 1 << Self::WIDTH };

    /// Marks a column that nothing was drawn to, past the end of a row.
    pub const HOLE: Self = Self { glyph: Glyph::HOLE, look: 0 };

    fn new(glyph: Glyph, style: StyleId, width: u8) -> Self {
        Self { glyph, look: (style.0 & Self::STYLE) | u32::from(width) << Self::WIDTH }
    }

    pub fn style(self) -> StyleId {
        StyleId(self.look & Self::STYLE)
    }

    pub fn set_style(&mut self, style: StyleId) {
        self.look = (self.look & !Self::STYLE) | (style.0 & Self::STYLE);
    }

    /// Columns the character takes, zero for invisible ones.
    pub fn width(self) -> i32 {
        i32::from((self.look >> Self::WIDTH) as u8)
    }

    /// Consists only of characters that must not take up a cell.
    pub fn is_ignorable(self) -> bool {
        self.look & Self::IGNORABLE != 0
    }

    pub fn is_newline(self) -> bool {
        self.glyph == Glyph(u32::from('\n'))
    }

    pub fn is_hole(self) -> bool {
        self.glyph == Glyph::HOLE
    }

    pub fn is_unstyled(self) -> bool {
        self.style() == StyleId::default()
    }

    /// Covered by the wide character before it.
    pub fn is_continuation(self) -> bool {
        self.glyph == Glyph::CONTINUATION
    }

    /// The cell for a column that this wide character covers after its first one.
    pub fn continuation(self) -> Self {
        Self::new(Glyph::CONTINUATION, self.style(), 0)
    }

    /// Whether two rows look the same.
    pub fn are_equal(a: &[Self], b: &[Self]) -> bool {
        // Comparing several cells at once is a lot faster than stopping at the first difference.
        let differs = |a: &Self, b: &Self| (a.glyph.0 ^ b.glyph.0) | (a.look ^ b.look);
        a.len() == b.len()
            && a.chunks(16)
                .zip(b.chunks(16))
                .all(|(a, b)| a.iter().zip(b).fold(0, |differences, (a, b)| differences | differs(a, b)) == 0)
    }

    /// A space with this cell's style, for when only half of a wide character is visible.
    pub fn blanked(self) -> Self {
        Self::new(Self::BLANK.glyph, self.style(), 1)
    }
}

struct Style {
    codes: Rc<[Code]>,
    /// Styles reached from this one by applying one more code.
    next: FastMap<Rc<str>, StyleId>,
}

pub struct StyleTable {
    styles: Vec<Style>,
    ids: FastMap<Rc<[Code]>, StyleId>,
    transitions: FastMap<(StyleId, StyleId), Rc<str>>,
    /// What a style turns into when it is printed after another style and parsed again.
    settled: FastMap<(StyleId, StyleId, StyleId), StyleId>,
    long_glyphs: Vec<Rc<str>>,
    long_glyph_ids: FastMap<Rc<str>, u32>,
    /// Changes when all cells made before become invalid.
    generation: u32,
}

impl Default for StyleTable {
    fn default() -> Self {
        let mut table = Self {
            styles: Vec::new(),
            ids: FastMap::default(),
            transitions: FastMap::default(),
            settled: FastMap::default(),
            long_glyphs: Vec::new(),
            long_glyph_ids: FastMap::default(),
            generation: 0,
        };
        table.intern(Rc::from([]));
        table
    }
}

impl StyleTable {
    /// Forget everything if the table grew large. Cells from before can't be used anymore, which
    /// [`StyleTable::generation`] tells.
    pub fn recycle(&mut self) {
        if self.styles.len() > MAX_STYLES || self.long_glyphs.len() > MAX_STYLES {
            *self = Self { generation: self.generation.wrapping_add(1), ..Self::default() };
        }
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    fn intern(&mut self, codes: Rc<[Code]>) -> StyleId {
        if let Some(&id) = self.ids.get(&codes) {
            return id;
        }
        let id = StyleId(self.styles.len() as u32);
        self.styles.push(Style { codes: Rc::clone(&codes), next: FastMap::default() });
        self.ids.insert(codes, id);
        id
    }

    fn codes(&self, id: StyleId) -> &Rc<[Code]> {
        &self.styles[id.0 as usize].codes
    }

    /// The style after applying one more SGR or link code.
    fn apply(&mut self, id: StyleId, code: &str) -> StyleId {
        if let Some(&next) = self.styles[id.0 as usize].next.get(code) {
            return next;
        }
        let mut codes = self.codes(id).to_vec();
        let start: Rc<str> = Rc::from(code);
        reduce(&mut codes, Rc::clone(&start));
        let next = self.intern(Rc::from(codes));
        self.styles[id.0 as usize].next.insert(start, next);
        next
    }

    fn glyph(&mut self, grapheme: &str) -> Glyph {
        let mut chars = grapheme.chars();
        if let (Some(only), None) = (chars.next(), chars.next()) {
            return Glyph(only.into());
        }
        let index = self.long_glyph_ids.get(grapheme).copied().unwrap_or_else(|| {
            let glyph: Rc<str> = Rc::from(grapheme);
            self.long_glyphs.push(Rc::clone(&glyph));
            let index = self.long_glyphs.len() as u32 - 1;
            self.long_glyph_ids.insert(glyph, index);
            index
        });
        Glyph(Glyph::INTERNED | index)
    }

    /// Split a styled string into cells. Escape codes that aren't styles or links are dropped.
    pub fn parse(&mut self, s: &str, cells: &mut Vec<Cell>) {
        let bytes = s.as_bytes();
        let mut style = StyleId::default();
        let mut i = 0;
        cells.reserve(s.len());
        while i < bytes.len() {
            if bytes[i] == ESC
                && let Some(end) = self.parse_code(s, i, &mut style)
            {
                // A mark right after a code belongs to the code's last character.
                i = if bytes.get(end).is_none_or(u8::is_ascii) {
                    end
                } else {
                    let last = end - s[..end].chars().next_back().map_or(1, char::len_utf8);
                    last + first_grapheme(&s[last..]).len()
                };
                continue;
            }
            if matches!(bytes[i], 0x20..=0x7e) && bytes.get(i + 1).is_none_or(u8::is_ascii) {
                cells.push(Cell::new(Glyph(bytes[i].into()), style, 1));
                i += 1;
                continue;
            }
            if let Some(only) = first_alone(&s[i..]) {
                cells.push(Cell::new(Glyph(only.into()), style, east_asian_width(only) as u8));
                i += only.len_utf8();
                continue;
            }
            let grapheme = first_grapheme(&s[i..]);
            i += grapheme.len();
            let width = grapheme_width(grapheme).min(255) as u8;
            let mut cell = Cell::new(self.glyph(grapheme), style, width);
            if grapheme.chars().all(is_ignorable) {
                cell.look |= Cell::IGNORABLE;
            }
            cells.push(cell);
        }
    }

    /// Apply the escape code at `start` to `style` and return where the code ends.
    fn parse_code(&mut self, s: &str, start: usize, style: &mut StyleId) -> Option<usize> {
        let bytes = s.as_bytes();
        match bytes.get(start + 1)? {
            b'[' => {
                let body = start + 2;
                let len = bytes[body..].iter().take_while(|b| matches!(b, b'0'..=b'9' | b';')).count();
                let end = body + len;
                if bytes.get(end) != Some(&b'm') {
                    return None;
                }
                if s[body..end].contains(';') {
                    self.apply_compound(&s[body..end], style);
                } else {
                    *style = self.apply(*style, &s[start..=end]);
                }
                Some(end + 1)
            }
            b']' => {
                let link_uri = s[start + 2..]
                    .starts_with("8;")
                    .then(|| s[start + 4..].find(';'))
                    .flatten()
                    .and_then(|i| osc_end(bytes, start + 4 + i + 1));
                if let Some(end) = link_uri {
                    *style = self.apply(*style, &s[start..end]);
                    return Some(end);
                }
                osc_end(bytes, start + 2)
            }
            _ => None,
        }
    }

    /// Apply codes like `1;3;31` one by one, keeping extended colors together.
    fn apply_compound(&mut self, parameters: &str, style: &mut StyleId) {
        let parts: Vec<&str> = parameters.split(';').collect();
        let mut i = 0;
        while i < parts.len() {
            let is_extended = matches!(parts[i], "38" | "48" | "58");
            let len = match parts.get(i + 1) {
                Some(&"5") if is_extended && i + 2 < parts.len() => 3,
                Some(&"2") if is_extended && i + 4 < parts.len() => 5,
                _ => 1,
            };
            *style = self.apply(*style, &format!("\x1b[{}m", parts[i..i + len].join(";")));
            i += len;
        }
    }

    /// The codes that switch from one style to another.
    pub fn transition(&mut self, from: StyleId, to: StyleId) -> Rc<str> {
        if let Some(codes) = self.transitions.get(&(from, to)) {
            return Rc::clone(codes);
        }
        let codes: Rc<str> = Rc::from(diff(self.codes(from), self.codes(to)));
        self.transitions.insert((from, to), Rc::clone(&codes));
        codes
    }

    /// Change the styles of a line to what they are after [`StyleTable::write`] and
    /// [`StyleTable::parse`]. Only the order of their codes can differ.
    pub fn settle(&mut self, cells: &mut [Cell]) {
        let (mut from, mut settled) = (StyleId::default(), StyleId::default());
        for cell in cells {
            if cell.style() != from {
                let to = cell.style();
                settled = match self.settled.get(&(settled, from, to)) {
                    Some(&settled) => settled,
                    None => {
                        let codes = self.transition(from, to);
                        let mut style = settled;
                        let mut i = 0;
                        while let Some(end) = self.parse_code(&codes, i, &mut style) {
                            i = end;
                        }
                        self.settled.insert((settled, from, to), style);
                        style
                    }
                };
                from = to;
            }
            cell.set_style(settled);
        }
    }

    fn push_glyph(&self, glyph: Glyph, out: &mut String) {
        if let Some(only) = char::from_u32(glyph.0) {
            out.push(only);
        } else if glyph.0 & Glyph::INTERNED != 0 {
            out.push_str(&self.long_glyphs[(glyph.0 & !Glyph::INTERNED) as usize]);
        }
    }

    /// Turn cells back into a string that starts and ends unstyled.
    pub fn write(&mut self, cells: impl IntoIterator<Item = Cell>, out: &mut String) {
        let mut style = StyleId::default();
        for cell in cells {
            if cell.style() != style {
                out.push_str(&self.transition(style, cell.style()));
                style = cell.style();
            }
            self.push_glyph(cell.glyph, out);
        }
        if style != StyleId::default() {
            out.push_str(&self.transition(style, StyleId::default()));
        }
    }
}

/// End of an OSC payload: just past a `BEL`, `ESC \` or C1 `ST` terminator.
fn osc_end(bytes: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while let Some(&b) = bytes.get(i) {
        match b {
            BEL => return Some(i + 1),
            ESC if bytes.get(i + 1) == Some(&b'\\') => return Some(i + 2),
            _ if c1_at(bytes, i) == Some(0x9c) => return Some(i + 2),
            _ => i += char_len(b),
        }
    }
    None
}

/// Add a code to a minimal list, removing what it overrides or ends.
fn reduce(codes: &mut Vec<Code>, start: Rc<str>) {
    match End::parse(&start) {
        Some(End::Sgr(0)) => codes.clear(),
        Some(end) => codes.retain(|c| c.end.normalized() != end.normalized()),
        None => {
            let code = Code { end: End::of(&start), start };
            if code.is_intensity() {
                if !codes.contains(&code) {
                    codes.push(code);
                }
            } else {
                codes.retain(|c| c.end.normalized() != code.end.normalized());
                codes.push(code);
            }
        }
    }
}

fn diff(from: &[Code], to: &[Code]) -> String {
    let undo: Vec<&Code> = from
        .iter()
        .filter(|code| {
            if code.is_intensity() {
                !to.iter().any(|c| c.start == code.start)
            } else {
                !to.iter().any(|c| c.end.normalized() == code.end.normalized())
            }
        })
        .collect();
    // 22 turns off both bold and dim, so whichever stays active has to be added again.
    let undoes_intensity = undo.iter().any(|code| code.is_intensity());

    let mut codes: Vec<&str> = undo.iter().rev().map(|code| code.end.as_str()).collect();
    codes.extend(
        to.iter()
            .filter(|code| {
                !from.iter().any(|c| c.start == code.start) || (undoes_intensity && code.is_intensity())
            })
            .map(|code| &*code.start),
    );

    let mut out = String::new();
    for (i, code) in codes.iter().enumerate() {
        if !codes[..i].contains(code) {
            out.push_str(code);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_difference_between_rows_counts() {
        let row = vec![Cell::BLANK; 40];
        assert!(Cell::are_equal(&row, &row.clone()));
        assert!(Cell::are_equal(&[], &[]));
        assert!(!Cell::are_equal(&row, &row[1..]));
        for index in 0..row.len() {
            for other in [
                Cell::new(Glyph(u32::from('x')), StyleId::default(), 1),
                Cell::new(Cell::BLANK.glyph, StyleId(1), 1),
                Cell::new(Cell::BLANK.glyph, StyleId::default(), 2),
            ] {
                let mut changed = row.clone();
                changed[index] = other;
                assert!(!Cell::are_equal(&row, &changed) && !Cell::are_equal(&changed, &row));
            }
        }
    }
}
