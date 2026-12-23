//! Port of `cli-truncate` 6.2.

use super::ESC;
use super::slice::slice_ansi;
use super::width::string_width;

const ELLIPSIS: &str = "…";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TruncatePosition {
    Start,
    Middle,
    End,
}

/// Shorten a single line to `columns`, marking the cut with `…`.
pub fn truncate(text: &str, columns: f64, position: TruncatePosition) -> String {
    let columns = columns.floor();
    if columns < 1.0 {
        return String::new();
    }
    let width = string_width(text);
    if width as f64 <= columns {
        return text.to_owned();
    }
    let columns = columns as usize;
    if columns == 1 {
        return ELLIPSIS.to_owned();
    }

    let available = columns - 1;
    let left = |width| slice_ansi(text, 0, width);
    let right = |visible| slice_ansi(text, width - visible, width);
    match position {
        TruncatePosition::Start => {
            let mut text = right(available);
            text.insert_str(leading_sgr_end(&text), ELLIPSIS);
            text
        }
        TruncatePosition::End => {
            let mut text = left(available);
            text.insert_str(trailing_sgr_start(&text), ELLIPSIS);
            text
        }
        TruncatePosition::Middle => {
            let half = (columns / 2).min(available);
            left(half) + ELLIPSIS + &right(available - half)
        }
    }
}

fn is_sgr_parameter(b: u8) -> bool {
    matches!(b, b'0'..=b';')
}

/// End of the style codes at the start of `s`, so the ellipsis inherits them.
fn leading_sgr_end(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut end = 0;
    while bytes[end..].starts_with(b"\x1b[") {
        let parameters = bytes[end + 2..].iter().take_while(|&&b| is_sgr_parameter(b)).count();
        let terminator = end + 2 + parameters;
        if bytes.get(terminator) != Some(&b'm') {
            break;
        }
        end = terminator + 1;
    }
    end
}

/// Start of the style codes at the end of `s`.
fn trailing_sgr_start(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut start = bytes.len();
    while start > 1 && bytes[start - 1] == b'm' {
        let parameters = bytes[..start - 1].iter().rev().take_while(|&&b| is_sgr_parameter(b)).count();
        let body = start - 1 - parameters;
        if body < 2 || bytes[body - 2] != ESC || bytes[body - 1] != b'[' {
            break;
        }
        start = body - 2;
    }
    start
}
