//! Port of Ink's `cursor-helpers`: moving between the end of a frame and the visible cursor.
//!
//! Rows are counted from the top of the frame. After writing a frame the cursor is on row
//! `line_count - 1`, whether or not the frame ends with a line break.

use super::escapes::{ERASE_DOWN, HIDE_CURSOR, SHOW_CURSOR, cursor_down, cursor_to, cursor_up, erase_lines};

/// Where to show the terminal's cursor, relative to the top left corner of the app's output.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CursorPosition {
    /// Column, starting at zero.
    pub x: usize,
    /// Row, starting at zero.
    pub y: usize,
}

/// Move from the end of the frame to `position` and show the cursor there.
pub fn cursor_suffix(bottom_line: usize, position: Option<CursorPosition>) -> String {
    let Some(CursorPosition { x, y }) = position else { return String::new() };
    let up = if bottom_line > y { cursor_up(bottom_line - y) } else { String::new() };
    up + &cursor_to(x) + SHOW_CURSOR
}

/// Move from `previous` back to the end of the frame.
pub fn return_to_bottom(line_count: usize, previous: Option<CursorPosition>) -> String {
    let Some(CursorPosition { y, .. }) = previous else { return String::new() };
    let down = if line_count > y + 1 { cursor_down(line_count - 1 - y) } else { String::new() };
    down + &cursor_to(0)
}

/// For when only the cursor moved.
pub fn cursor_only_sequence(
    was_shown: bool,
    line_count: usize,
    previous: Option<CursorPosition>,
    position: Option<CursorPosition>,
) -> String {
    let hide = if was_shown { HIDE_CURSOR } else { "" };
    let suffix = cursor_suffix(line_count.saturating_sub(1), position);
    format!("{hide}{}{suffix}", return_to_bottom(line_count, previous))
}

/// Has to come before erasing or rewriting a frame.
pub fn return_to_bottom_prefix(
    was_shown: bool,
    line_count: usize,
    previous: Option<CursorPosition>,
) -> String {
    if was_shown { HIDE_CURSOR.to_owned() + &return_to_bottom(line_count, previous) } else { String::new() }
}

/// Erase the previous frame.
///
/// A terminal that loses rows drops the ones below the cursor first. With a visible cursor the
/// frame's top is therefore found from there, because its bottom may be gone.
pub fn erase_frame(line_count: usize, previous: Option<CursorPosition>) -> String {
    let Some(CursorPosition { y, .. }) = previous else { return erase_lines(line_count) };
    let rows = y.min(line_count.saturating_sub(1));
    let up = if rows > 0 { cursor_up(rows) } else { String::new() };
    format!("{HIDE_CURSOR}{up}{}{ERASE_DOWN}", cursor_to(0))
}
