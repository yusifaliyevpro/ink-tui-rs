//! Port of Ink's `line-update`: rewrites only the part of a line that changed.

use super::escapes::{ERASE_END_LINE, cursor_to};
use crate::text::unicode::graphemes;
use crate::text::width::string_width;

/// The sequence that turns `previous` into `next` on the cursor's row.
///
/// The unchanged start of the line stays on screen when that is safe and shorter.
pub fn line_update(previous: &str, next: &str, columns: Option<usize>) -> String {
    let full = cursor_to(0) + ERASE_END_LINE + next;
    let Some(columns) = columns.filter(|columns| *columns > 0) else { return full };

    let common = common_prefix(previous, next);
    if common == 0 {
        return full;
    }
    let (previous_text, _) = split_styles(previous);
    let (next_text, codes) = split_styles(next);
    // Only styles can be repeated without side effects. Links, tabs and the like need a full write.
    if previous_text.chars().any(char::is_control) || next_text.chars().any(char::is_control) {
        return full;
    }

    // How much of the text without styles is unchanged. A code that differs counts from its start.
    let mut limit = common;
    for &(start, code) in &codes {
        if start >= common {
            break;
        }
        limit -= code.len().min(common - start);
    }

    let mut kept;
    if previous_text.is_ascii() && next_text.is_ascii() {
        kept = limit;
    } else {
        // Characters can't combine where two from ASCII meet, so comparing starts at the last such place.
        let bytes = next_text.as_bytes();
        kept = (1..limit).rev().find(|&at| bytes[at - 1].is_ascii() && bytes[at].is_ascii()).unwrap_or(0);
        let mut previous_graphemes = graphemes(&previous_text[kept..]);
        for grapheme in graphemes(&next_text[kept..]) {
            if kept + grapheme.len() > limit || previous_graphemes.next() != Some(grapheme) {
                break;
            }
            kept += grapheme.len();
        }
    }
    let column = string_width(&next_text[..kept]);

    // A full row leaves the cursor waiting to wrap, which moving to a column can't reproduce.
    if column == 0
        || column >= columns
        || column + string_width(&previous_text[kept..]) > columns
        || column + string_width(&next_text[kept..]) > columns
    {
        return full;
    }

    let mut offset = kept;
    let mut styles = String::new();
    for &(start, code) in &codes {
        if start > offset || start + code.len() > common {
            break;
        }
        offset += code.len();
        styles.push_str(code);
    }
    let partial = cursor_to(column) + ERASE_END_LINE + &styles + &next[offset..];
    if utf16_len(&partial) < utf16_len(&full) { partial } else { full }
}

/// Ink compares the lengths of JavaScript strings.
fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Length of the common start, which never ends inside a character.
fn common_prefix(a: &str, b: &str) -> usize {
    let len = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
    (0..=len).rev().find(|&len| a.is_char_boundary(len) && b.is_char_boundary(len)).unwrap_or(0)
}

/// The text without style codes, and the codes with their positions.
fn split_styles(line: &str) -> (String, Vec<(usize, &str)>) {
    let mut text = String::with_capacity(line.len());
    let mut codes = Vec::new();
    let mut end_of_last = 0;
    let mut from = 0;
    while let Some(found) = line[from..].find("\x1b[") {
        let start = from + found;
        let body = start + 2;
        let len = line[body..].bytes().take_while(|b| b.is_ascii_digit() || *b == b';').count();
        if line.as_bytes().get(body + len) == Some(&b'm') {
            let end = body + len + 1;
            text.push_str(&line[end_of_last..start]);
            codes.push((start, &line[start..end]));
            end_of_last = end;
            from = end;
        } else {
            from = body;
        }
    }
    text.push_str(&line[end_of_last..]);
    (text, codes)
}
