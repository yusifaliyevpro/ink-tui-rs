use unicode_segmentation::UnicodeSegmentation;

use super::tables;
pub use super::tables::{is_flag, properties};

#[inline]
pub fn has(c: char, flags: u8) -> bool {
    properties(c) & flags != 0
}

/// Prints nothing by itself: ignorable, control, format, or a combining mark.
#[inline]
pub fn is_invisible(c: char) -> bool {
    has(c, tables::INVISIBLE)
}

#[inline]
pub fn is_spacing_mark(c: char) -> bool {
    has(c, tables::SPACING_MARK)
}

#[inline]
pub fn is_pictographic(c: char) -> bool {
    has(c, tables::PICTOGRAPHIC)
}

#[inline]
pub fn is_ignorable(c: char) -> bool {
    has(c, tables::IGNORABLE)
}

#[inline]
pub fn is_mark(c: char) -> bool {
    has(c, tables::MARK)
}

/// Text-style symbol that becomes a double-width emoji when followed by U+FE0F.
#[inline]
pub fn takes_emoji_style(c: char) -> bool {
    has(c, tables::EMOJI_VS16)
}

/// Emoji that accepts a skin tone modifier.
#[inline]
pub fn takes_skin_tone(c: char) -> bool {
    has(c, tables::EMOJI_MODIFIABLE)
}

/// Columns taken by one code point, ignoring how it combines with its neighbours.
#[inline]
pub fn east_asian_width(c: char) -> usize {
    1 + usize::from(has(c, tables::WIDE))
}

/// The grapheme cluster at the start of `s`, which must begin at a cluster boundary.
#[inline]
pub fn first_grapheme(s: &str) -> &str {
    let bytes = s.as_bytes();
    // Two ASCII characters never share a cluster, except CR LF.
    match bytes {
        [] => "",
        [first, rest @ ..]
            if first.is_ascii() && *first != b'\r' && rest.first().is_none_or(u8::is_ascii) =>
        {
            &s[..1]
        }
        _ => s.graphemes(true).next().unwrap_or(""),
    }
}

pub fn graphemes(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = s;
    std::iter::from_fn(move || {
        let grapheme = first_grapheme(rest);
        rest = &rest[grapheme.len()..];
        (!grapheme.is_empty()).then_some(grapheme)
    })
}

/// JavaScript's `String.prototype.trimEnd`.
pub fn js_trim_end(s: &str) -> &str {
    s.trim_end_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}
