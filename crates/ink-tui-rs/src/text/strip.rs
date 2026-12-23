//! Port of `strip-ansi` 7.2 with the pattern from `ansi-regex` 6.6.

use std::borrow::Cow;

use super::{BEL, ESC, c1_at, char_len};

const C1_DCS: u8 = 0x90;
const C1_SOS: u8 = 0x98;
const C1_CSI: u8 = 0x9b;
const C1_ST: u8 = 0x9c;
const C1_OSC: u8 = 0x9d;
const C1_PM: u8 = 0x9e;
const C1_APC: u8 = 0x9f;

/// Remove ANSI escape codes.
pub fn strip_ansi(s: &str) -> Cow<'_, str> {
    let bytes = s.as_bytes();
    if !bytes.contains(&ESC) && !s.contains('\u{9b}') {
        return Cow::Borrowed(s);
    }

    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        match escape_end(bytes, i) {
            Some(end) => {
                out.push_str(&s[copied..i]);
                i = end;
                copied = end;
            }
            None => i += char_len(bytes[i]),
        }
    }
    out.push_str(&s[copied..]);
    Cow::Owned(out)
}

/// Where the escape code starting at `start` ends, if there is one.
fn escape_end(bytes: &[u8], start: usize) -> Option<usize> {
    let c1 = c1_at(bytes, start);
    if bytes[start] != ESC && c1.is_none() {
        return None;
    }
    let second = (c1.is_none()).then(|| bytes.get(start + 1).copied()).flatten();
    let body = start + 2;

    if second == Some(b']')
        && let Some(end) = linux_palette_end(bytes, body)
    {
        return Some(end);
    }
    if second == Some(b']') || c1 == Some(C1_OSC) {
        let end = control_string_payload_end(bytes, body, true);
        if bytes.get(end) == Some(&BEL) {
            return Some(end + 1);
        }
        if let Some(end) = string_terminator_end(bytes, end) {
            return Some(end);
        }
    }
    if matches!(second, Some(b'P' | b'X' | b'^' | b'_' | b'k'))
        || matches!(c1, Some(C1_DCS | C1_SOS | C1_PM | C1_APC))
    {
        let end = control_string_payload_end(bytes, body, false);
        if let Some(end) = string_terminator_end(bytes, end) {
            return Some(end);
        }
    }
    if second == Some(b'[') || c1 == Some(C1_CSI) {
        let i = skip(bytes, body, |b| matches!(b, 0x30..=0x3f));
        let i = skip(bytes, i, |b| matches!(b, 0x20..=0x2f));
        if matches!(bytes.get(i), Some(0x40..=0x7e)) {
            return Some(i + 1);
        }
    }
    match second? {
        0x20..=0x2f => {
            let i = skip(bytes, body, |b| matches!(b, 0x20..=0x2f));
            matches!(bytes.get(i), Some(0x30..=0x7e)).then_some(i + 1)
        }
        b'0'..=b'9'
        | b'A'..=b'P'
        | b'R'..=b'T'
        | b'Z'
        | b'c'
        | b'f'..=b'o'
        | b'q'..=b'u'
        | b'y'
        | b'='
        | b'>'
        | b'<'
        | b'~'
        | b'|'
        | b'}' => Some(body),
        _ => None,
    }
}

fn skip(bytes: &[u8], from: usize, matches: impl Fn(u8) -> bool) -> usize {
    bytes[from..].iter().position(|&b| !matches(b)).map_or(bytes.len(), |n| from + n)
}

fn string_terminator_end(bytes: &[u8], i: usize) -> Option<usize> {
    (bytes.get(i..i + 2) == Some(&[ESC, b'\\']) || c1_at(bytes, i) == Some(C1_ST)).then_some(i + 2)
}

/// Payloads stop at terminators, cancellations and C1 controls.
fn control_string_payload_end(bytes: &[u8], from: usize, stop_at_bell: bool) -> usize {
    let mut i = from;
    while let Some(&b) = bytes.get(i) {
        if matches!(b, 0x18 | 0x1a | ESC) || (stop_at_bell && b == BEL) || c1_at(bytes, i).is_some() {
            break;
        }
        i += char_len(b);
    }
    i
}

/// `ESC ] P` with seven hex digits or `ESC ] R`, which have no terminator of their own.
fn linux_palette_end(bytes: &[u8], body: usize) -> Option<usize> {
    let end = match bytes.get(body)? {
        b'R' => body + 1,
        b'P' if bytes.get(body + 1..body + 8)?.iter().all(u8::is_ascii_hexdigit) => body + 8,
        _ => return None,
    };
    if bytes.get(end) == Some(&BEL) {
        return Some(end + 1);
    }
    Some(string_terminator_end(bytes, end).unwrap_or(end))
}
