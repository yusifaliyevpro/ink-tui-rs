//! Port of Ink's `log-update`: replaces the previous frame with the next one.

use std::cell::RefCell;
use std::rc::Rc;

use super::OutputStream;
use super::cursor::{
    CursorPosition, cursor_only_sequence, cursor_suffix, erase_frame, return_to_bottom,
    return_to_bottom_prefix,
};
use super::escapes::{
    CURSOR_NEXT_LINE, ERASE_END_LINE, HIDE_CURSOR, SHOW_CURSOR, cursor_to, cursor_up, erase_lines,
};
use super::line_update::line_update;

/// Draws frames over each other.
pub struct LogUpdate {
    stream: Rc<dyn OutputStream>,
    options: LogUpdateOptions,
    state: RefCell<State>,
}

/// How frames are drawn.
#[derive(Clone, Copy, Default)]
pub struct LogUpdateOptions {
    /// Rewrite only lines that changed.
    pub is_incremental: bool,
    /// Leave the cursor visible while there are frames.
    pub shows_cursor: bool,
}

#[derive(Default)]
struct State {
    /// The frame on screen.
    output: String,
    line_count: usize,
    /// Terminal width when the frame was written.
    columns: Option<usize>,
    has_hidden_cursor: bool,
    cursor: Option<CursorPosition>,
    /// A position only counts for one frame, so that it doesn't outlive the component that set it.
    is_cursor_dirty: bool,
    previous_cursor: Option<CursorPosition>,
}

impl State {
    fn active_cursor(&self) -> Option<CursorPosition> {
        self.cursor.filter(|_| self.is_cursor_dirty)
    }

    fn has_changes(&self, text: &str) -> bool {
        text != self.output || self.active_cursor() != self.previous_cursor
    }

    fn forget_frame(&mut self) {
        self.output.clear();
        self.line_count = 0;
        self.previous_cursor = None;
    }
}

/// Lines with a trailing line break don't have another line after them.
fn visible_line_count(line_count: usize, text: &str) -> usize {
    if text.ends_with('\n') { line_count - 1 } else { line_count }
}

fn count_lines(text: &str) -> usize {
    // Small sums let the compiler count many bytes at once.
    let count = |bytes: &[u8]| bytes.iter().map(|&b| u8::from(b == b'\n')).sum::<u8>();
    text.as_bytes().chunks(255).map(|bytes| usize::from(count(bytes))).sum::<usize>() + 1
}

impl LogUpdate {
    /// Draw to a stream.
    pub fn new(stream: Rc<dyn OutputStream>, options: LogUpdateOptions) -> Self {
        let state = State { columns: stream.columns(), ..State::default() };
        Self { stream, options, state: RefCell::new(state) }
    }

    /// Writes happen after the state was updated, because the stream may call back into the app.
    fn write(&self, data: &str) {
        let _ = self.stream.write(data);
    }

    /// Replace the frame on screen. Returns whether anything had to be written.
    pub fn render(&self, text: &str) -> bool {
        if !self.options.shows_cursor && !self.state.borrow().has_hidden_cursor {
            self.state.borrow_mut().has_hidden_cursor = true;
            if self.stream.is_tty() {
                self.write(HIDE_CURSOR);
            }
        }
        let columns = self.stream.columns();
        let out = {
            let mut state = self.state.borrow_mut();
            let has_changes = state.has_changes(text);
            let cursor = state.active_cursor();
            state.is_cursor_dirty = false;
            if !has_changes {
                return false;
            }
            let previous_columns = std::mem::replace(&mut state.columns, columns);
            let line_count = count_lines(text);
            let previous = state.previous_cursor;
            let was_shown = previous.is_some();

            let out = if text == state.output {
                cursor_only_sequence(was_shown, state.line_count, previous, cursor)
            } else {
                let mut out = return_to_bottom_prefix(was_shown, state.line_count, previous);
                if self.options.is_incremental && text != "\n" && !state.output.is_empty() {
                    let columns_for_diff = (columns == previous_columns).then_some(columns);
                    push_changes(&mut out, &state.output, text, columns_for_diff);
                } else {
                    out += &erase_lines(state.line_count);
                    out += text;
                }
                out += &cursor_suffix(line_count - 1, cursor);
                text.clone_into(&mut state.output);
                state.line_count = line_count;
                out
            };
            state.previous_cursor = cursor;
            out
        };
        self.write(&out);
        true
    }

    /// Erase the frame on screen.
    pub fn clear(&self) {
        let out = {
            let mut state = self.state.borrow_mut();
            let out = erase_frame(state.line_count, state.previous_cursor);
            state.forget_frame();
            out
        };
        self.write(&out);
    }

    /// Leave the frame on screen for good, and show the cursor below it.
    pub fn done(&self) {
        let out = {
            let mut state = self.state.borrow_mut();
            let out = state.previous_cursor.map(|cursor| return_to_bottom(state.line_count, Some(cursor)));
            state.forget_frame();
            state.has_hidden_cursor = false;
            out
        };
        if let Some(out) = out {
            self.write(&out);
        }
        if !self.options.shows_cursor && self.stream.is_tty() {
            self.write(SHOW_CURSOR);
        }
    }

    /// Forget the frame on screen without erasing it.
    pub fn reset(&self) {
        self.state.borrow_mut().forget_frame();
    }

    /// Take note of a frame that was written by other means.
    pub fn sync(&self, text: &str) {
        let columns = self.stream.columns();
        let out = {
            let mut state = self.state.borrow_mut();
            let cursor = state.active_cursor();
            state.is_cursor_dirty = false;
            state.columns = columns;
            text.clone_into(&mut state.output);
            state.line_count = count_lines(text);
            let was_shown = state.previous_cursor.is_some();
            state.previous_cursor = cursor;
            match cursor {
                Some(_) => Some(cursor_suffix(state.line_count - 1, cursor)),
                None if was_shown => Some(HIDE_CURSOR.to_owned()),
                None => None,
            }
        };
        if let Some(out) = out {
            self.write(&out);
        }
    }

    /// Set where the cursor goes after the next frame.
    pub fn set_cursor_position(&self, position: Option<CursorPosition>) {
        let mut state = self.state.borrow_mut();
        state.cursor = position;
        state.is_cursor_dirty = true;
    }

    /// Whether the cursor has to move even if the frame stays the same.
    pub fn is_cursor_dirty(&self) -> bool {
        self.state.borrow().is_cursor_dirty
    }

    /// Whether drawing this text would write anything.
    pub fn will_render(&self, text: &str) -> bool {
        self.state.borrow().has_changes(text)
    }

    /// Where the cursor is shown in the frame on screen.
    pub fn cursor_position(&self) -> Option<CursorPosition> {
        self.state.borrow().previous_cursor
    }
}

/// Go over the frame line by line and write only what changed. `columns` is only given when the
/// terminal's width is the same as for the previous frame.
fn push_changes(out: &mut String, previous: &str, next: &str, columns: Option<Option<usize>>) {
    let previous_lines: Vec<&str> = previous.split('\n').collect();
    let next_lines: Vec<&str> = next.split('\n').collect();
    let visible = visible_line_count(next_lines.len(), next);
    let previous_visible = visible_line_count(previous_lines.len(), previous);
    let has_trailing_newline = next.ends_with('\n');

    if visible < previous_visible {
        let extra = usize::from(previous.ends_with('\n'));
        *out += &erase_lines(previous_visible - visible + extra);
        *out += &cursor_up(visible);
    } else if previous_lines.len() > 1 {
        *out += &cursor_up(previous_lines.len() - 1);
    }

    for (index, line) in next_lines.iter().take(visible).enumerate() {
        // Without a final line break the cursor has to stay on the last line.
        let moves_on = index + 1 < visible || has_trailing_newline;
        if index < previous_visible && previous_lines[index] == *line {
            if moves_on {
                *out += CURSOR_NEXT_LINE;
            }
            continue;
        }
        match columns {
            Some(columns) if next_lines.len() == previous_lines.len() => {
                *out += &line_update(previous_lines[index], line, columns);
            }
            _ => {
                *out += &cursor_to(0);
                *out += ERASE_END_LINE;
                *out += line;
            }
        }
        if moves_on {
            out.push('\n');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_any_number_of_lines() {
        for count in [0, 1, 7, 254, 255, 256, 1000] {
            assert_eq!(count_lines(&"\n".repeat(count)), count + 1);
            assert_eq!(count_lines(&"some text\n".repeat(count)), count + 1);
        }
    }
}
