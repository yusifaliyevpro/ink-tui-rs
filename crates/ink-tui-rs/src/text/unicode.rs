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

/// Letters, symbols and lines that never share a cluster with each other.
#[inline]
fn stands_alone(c: char) -> bool {
    matches!(
        c,
        ' '..='~'
            | '\u{c0}'..='\u{2ff}'
            | '\u{370}'..='\u{482}'
            | '\u{48a}'..='\u{52f}'
            | '\u{2010}'..='\u{2027}'
            | '\u{2190}'..='\u{2bff}'
            | '\u{3041}'..='\u{3096}'
            | '\u{30a1}'..='\u{30fa}'
            | '\u{4e00}'..='\u{9fff}'
    )
}

/// The first character if it is a cluster of its own, which can be told quickly for the common ones.
#[inline]
pub fn first_alone(s: &str) -> Option<char> {
    let mut chars = s.chars();
    chars.next().filter(|c| stands_alone(*c) && chars.next().is_none_or(stands_alone))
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
        _ => match first_alone(s) {
            Some(first) => &s[..first.len_utf8()],
            None => s.graphemes(true).next().unwrap_or(""),
        },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_that_stand_alone_are_clusters_of_their_own() {
        let all: Vec<char> = (0..=0x2_ffff).filter_map(char::from_u32).filter(|c| stands_alone(*c)).collect();
        assert!(all.len() > 20_000);
        for (index, &c) in all.iter().enumerate() {
            let other = all[(index * 7919) % all.len()];
            let text = String::from_iter([c, c, other, c]);
            assert!(!is_invisible(c) && !is_ignorable(c), "{c:?} is visible");
            assert_eq!(text.graphemes(true).count(), 4, "{:?}", text.escape_unicode().to_string());
            assert_eq!(graphemes(&text).collect::<Vec<_>>(), text.graphemes(true).collect::<Vec<_>>());
        }
        // Marks after them still join.
        for text in ["é\u{301}", "│\u{fe0f}│", "❤\u{fe0f}", "か\u{3099}", "a\u{200d}b", "↔\u{fe0f}x"]
        {
            assert_eq!(graphemes(text).collect::<Vec<_>>(), text.graphemes(true).collect::<Vec<_>>());
        }
    }
}
