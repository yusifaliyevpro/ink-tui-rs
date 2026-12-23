//! Escape sequences that move the cursor and erase text: the parts of `ansi-escapes` that Ink uses.

pub const SHOW_CURSOR: &str = "\x1b[?25h";
pub const HIDE_CURSOR: &str = "\x1b[?25l";
pub const ERASE_END_LINE: &str = "\x1b[K";
pub const ERASE_DOWN: &str = "\x1b[J";
pub const CURSOR_NEXT_LINE: &str = "\x1b[E";
pub const ENTER_ALTERNATE_SCREEN: &str = "\x1b[?1049h";
pub const EXIT_ALTERNATE_SCREEN: &str = "\x1b[?1049l";
/// Everything between these two appears on screen at once.
pub const BEGIN_SYNC: &str = "\x1b[?2026h";
pub const END_SYNC: &str = "\x1b[?2026l";
pub const ENABLE_PASTE: &str = "\x1b[?2004h";
pub const DISABLE_PASTE: &str = "\x1b[?2004l";

/// Clears what is visible without touching the scrollback.
///
/// Ink avoids `CSI 2J`, because some terminals move the screen's content to the scrollback for it.
pub const HOME_AND_ERASE_DOWN: &str = "\x1b[1;1H\x1b[J";

pub fn cursor_to(column: usize) -> String {
    format!("\x1b[{}G", column + 1)
}

pub fn cursor_up(rows: usize) -> String {
    format!("\x1b[{rows}A")
}

pub fn cursor_down(rows: usize) -> String {
    format!("\x1b[{rows}B")
}

/// Erase the current row and the `count - 1` rows above it, leaving the cursor at the top left.
pub fn erase_lines(count: usize) -> String {
    let mut out = String::with_capacity(count * 8);
    for row in 0..count {
        out.push_str("\x1b[2K");
        if row < count - 1 {
            out.push_str("\x1b[1A");
        }
    }
    if count > 0 {
        out.push_str("\x1b[G");
    }
    out
}
