//! Styled terminal text: measuring, wrapping, truncating and coloring strings that contain ANSI codes.
//!
//! Ports of the npm packages Ink builds on (`string-width`, `strip-ansi`, `wrap-ansi`, `slice-ansi`,
//! `cli-truncate`, `chalk`, `@alcalzone/ansi-tokenize`) plus Ink's own text helpers.

pub mod cache;
pub mod color;
pub mod sanitize;
pub mod slice;
pub mod strip;
pub mod styled;
mod tables;
pub mod tokenizer;
pub mod truncate;
pub mod unicode;
pub mod width;
pub mod wrap;
pub mod wrap_text;

pub(crate) const ESC: u8 = 0x1b;
pub(crate) const BEL: u8 = 0x07;

/// The C1 control character starting at byte `i`, which UTF-8 encodes as `C2 80..=9F`.
#[inline]
pub(crate) fn c1_at(bytes: &[u8], i: usize) -> Option<u8> {
    match bytes.get(i..i + 2) {
        Some(&[0xc2, c @ 0x80..=0x9f]) => Some(c),
        _ => None,
    }
}

/// Length in bytes of the character starting at a character boundary.
#[inline]
pub(crate) fn char_len(first: u8) -> usize {
    match first {
        0..=0x7f => 1,
        0x80..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

#[inline]
pub(crate) fn is_printable_ascii(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, 0x20..=0x7e))
}
