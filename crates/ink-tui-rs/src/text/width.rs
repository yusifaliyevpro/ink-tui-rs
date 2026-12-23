//! Port of `string-width` 8.3.

use super::strip::strip_ansi;
use super::unicode::{
    east_asian_width, graphemes, is_flag, is_invisible, is_pictographic, is_spacing_mark, takes_emoji_style,
    takes_skin_tone,
};
use super::{ESC, is_printable_ascii};

const ZWJ: char = '\u{200d}';
const EMOJI_STYLE: char = '\u{fe0f}';
const KEYCAP: char = '\u{20e3}';
/// Real emoji clusters are shorter than this many UTF-16 units.
const MAX_EMOJI_UNITS: usize = 50;

/// Columns `s` takes in a terminal. ANSI escape codes take none.
pub fn string_width(s: &str) -> usize {
    if is_printable_ascii(s) {
        return s.len();
    }
    if s.as_bytes().contains(&ESC) || s.contains('\u{9b}') {
        return plain_width(&strip_ansi(s));
    }
    plain_width(s)
}

/// Like [`string_width`] for text that is known to have no escape codes.
pub fn plain_width(s: &str) -> usize {
    if is_printable_ascii(s) {
        return s.len();
    }
    graphemes(s).map(grapheme_width).sum()
}

/// Width of the widest line in `s`.
pub fn widest_line(s: &str) -> usize {
    s.split('\n').map(string_width).max().unwrap_or(0)
}

pub fn grapheme_width(grapheme: &str) -> usize {
    let mut chars = grapheme.chars();
    let Some(first) = chars.next() else { return 0 };
    if chars.as_str().is_empty() {
        return if is_invisible(first) { 0 } else { east_asian_width(first) };
    }

    // The cluster from its first visible character on; nothing visible means no width.
    let Some(start) = grapheme.find(|c| !is_invisible(c)) else { return 0 };
    if is_double_width_emoji(grapheme) {
        return 2;
    }

    let visible = &grapheme[start..];
    if let Some(width) = hangul_width(visible) {
        return width;
    }
    let mut chars = visible.chars();
    let base = chars.next().map_or(0, east_asian_width);
    base + chars
        .filter(|&c| is_spacing_mark(c) || matches!(c, '\u{ff00}'..='\u{ffef}'))
        .map(east_asian_width)
        .sum::<usize>()
}

/// Emoji sequences that are double-width even though their first code point is not.
fn is_double_width_emoji(grapheme: &str) -> bool {
    let mut chars = grapheme.chars();
    let (Some(first), Some(second)) = (chars.next(), chars.next()) else { return false };
    let third = chars.next();
    let is_key = matches!(first, '0'..='9' | '#' | '*');

    match (second, third) {
        (EMOJI_STYLE, None) if takes_emoji_style(first) => return true,
        ('\u{1f3fb}'..='\u{1f3ff}', None) if takes_skin_tone(first) => return true,
        (KEYCAP, None) if is_key => return true,
        (EMOJI_STYLE, Some(KEYCAP)) if is_key && chars.next().is_none() => return true,
        (_, None) => {
            let letter = |c: char| (c as u32).wrapping_sub(0x1f1e6);
            return is_flag(letter(first), letter(second));
        }
        _ => {}
    }

    grapheme.contains(ZWJ)
        && grapheme.chars().map(char::len_utf16).sum::<usize>() <= MAX_EMOJI_UNITS
        && grapheme.chars().filter(|&c| is_pictographic(c)).count() >= 2
}

fn is_leading_jamo(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{115f}' | '\u{a960}'..='\u{a97c}')
}

fn is_vowel_jamo(c: char) -> bool {
    matches!(c, '\u{1160}'..='\u{11a7}' | '\u{d7b0}'..='\u{d7c6}')
}

fn is_trailing_jamo(c: char) -> bool {
    matches!(c, '\u{11a8}'..='\u{11ff}' | '\u{d7cb}'..='\u{d7fb}')
}

/// Width of a cluster that starts with Hangul jamo. Each L+V(+T) group is one double-width
/// syllable, and jamo that don't form a syllable add up.
fn hangul_width(visible: &str) -> Option<usize> {
    let is_jamo = |c| is_leading_jamo(c) || is_vowel_jamo(c) || is_trailing_jamo(c);
    if !visible.chars().next().is_some_and(is_jamo) {
        return None;
    }

    let mut chars = visible.chars().filter(|&c| !is_invisible(c)).peekable();
    let mut width = 0;
    while let Some(c) = chars.next() {
        if !is_jamo(c) {
            // A precomposed syllable or other character ends the jamo run.
            return Some(width + east_asian_width(c) + chars.map(east_asian_width).sum::<usize>());
        }
        if is_leading_jamo(c) && chars.next_if(|&next| is_vowel_jamo(next)).is_some() {
            chars.next_if(|&next| is_trailing_jamo(next));
            width += 2;
        } else {
            width += east_asian_width(c);
        }
    }
    Some(width)
}
