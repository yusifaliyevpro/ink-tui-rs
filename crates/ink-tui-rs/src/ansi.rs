//! Helpers for text that may contain ANSI escape codes.
//!
//! They do what the npm packages `string-width`, `strip-ansi`, `wrap-ansi`, `slice-ansi` and
//! `cli-truncate` do for Ink apps.

pub use crate::text::slice::slice_ansi;
pub use crate::text::strip::strip_ansi;
pub use crate::text::truncate::TruncatePosition;
pub use crate::text::width::{string_width, widest_line};

use crate::text::truncate::truncate;
use crate::text::wrap::{self, WrapMode};

/// Break lines that are longer than `columns`, the way `<Text>` does.
///
/// ```
/// assert_eq!(ink_tui::ansi::wrap_ansi("Hello World", 7), "Hello \nWorld");
/// ```
pub fn wrap_ansi(text: &str, columns: usize) -> String {
    wrap::wrap_ansi(text, columns as f64, WrapMode::Word)
}

/// Shorten a single line to `columns`, with `…` where something was cut.
///
/// ```
/// use ink_tui::ansi::{TruncatePosition, truncate_ansi};
///
/// assert_eq!(truncate_ansi("Hello World", 7, TruncatePosition::End), "Hello …");
/// ```
pub fn truncate_ansi(line: &str, columns: usize, position: TruncatePosition) -> String {
    truncate(line, columns as f64, position)
}
