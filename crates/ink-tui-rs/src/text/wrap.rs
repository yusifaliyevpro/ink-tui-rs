//! Port of `wrap-ansi` 10, limited to the `trim: false` mode Ink uses.

use std::borrow::Cow;
use std::fmt::Write;

use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

use super::unicode::graphemes;
use super::width::{grapheme_width, plain_width};
use super::{BEL, ESC, c1_at, char_len, is_printable_ascii};

const TAB_SIZE: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WrapMode {
    /// Break between words, and inside words that are longer than a row.
    Word,
    /// Break anywhere, filling every row.
    Character,
    /// Only expand tabs, normalize text and isolate styles per line.
    None,
}

/// Wrap every line of `text` to `columns`, closing styles and links at each break and reopening
/// them on the next row.
pub fn wrap_ansi(text: &str, columns: f64, mode: WrapMode) -> String {
    let text = normalize(text);
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut rest: &str = &text;
    loop {
        let (line, next) = match rest.split_once('\n') {
            Some((line, next)) => (line.strip_suffix('\r').unwrap_or(line), Some(next)),
            None => (rest, None),
        };
        wrap_line(&expand_tabs(line), columns, mode, &mut out);
        let Some(next) = next else { return out };
        out.push('\n');
        rest = next;
    }
}

enum Segment<'a> {
    Text(&'a str),
    Escape(&'a str),
}

#[derive(Clone, Copy)]
enum Escape<'a> {
    Sgr(&'a str),
    Link { parameters: &'a str, uri: &'a str },
    Other,
}

/// Match a complete escape sequence starting at byte `start`.
fn match_escape(s: &str, start: usize) -> Option<(usize, Escape<'_>)> {
    let bytes = s.as_bytes();
    let body = start + 2;
    let is_c1_csi = c1_at(bytes, start) == Some(0x9b);

    if is_c1_csi || bytes.get(start..body) == Some(b"\x1b[") {
        let skip = |from: usize, test: fn(u8) -> bool| {
            bytes[from..].iter().position(|&b| !test(b)).map_or(bytes.len(), |n| from + n)
        };
        let end = skip(body, |b| matches!(b, b'0'..=b';'));
        if bytes.get(end) == Some(&b'm') {
            return Some((end + 1, Escape::Sgr(&s[body..end])));
        }
        let end = skip(end, |b| matches!(b, 0x30..=0x3f));
        let end = skip(end, |b| matches!(b, 0x20..=0x2f));
        return matches!(bytes.get(end), Some(0x40..=0x7e)).then_some((end + 1, Escape::Other));
    }

    if bytes.get(start..body) != Some(b"\x1b]") {
        return None;
    }
    let mut end = body;
    while let Some(&b) = bytes.get(end) {
        if b < 0x20 || b == 0x7f || c1_at(bytes, end).is_some() {
            break;
        }
        end += char_len(b);
    }
    let terminated = match bytes.get(end..) {
        Some([BEL, ..]) => end + 1,
        Some([ESC, b'\\', ..]) => end + 2,
        _ => return None,
    };
    let link = s[body..end].strip_prefix("8;").and_then(|link| link.split_once(';'));
    Some((terminated, link.map_or(Escape::Other, |(parameters, uri)| Escape::Link { parameters, uri })))
}

#[inline]
fn is_introducer(bytes: &[u8], i: usize) -> bool {
    bytes[i] == ESC || c1_at(bytes, i) == Some(0x9b)
}

/// Alternating runs of plain text and complete escape sequences. A character that looks like the
/// start of a sequence but isn't one stays plain text.
fn segments(s: &str) -> impl Iterator<Item = Segment<'_>> {
    let bytes = s.as_bytes();
    let mut position = 0;
    let mut pending = None;
    std::iter::from_fn(move || {
        if let Some(segment) = pending.take() {
            return Some(segment);
        }
        let start = position;
        let mut i = start;
        while i < bytes.len() {
            if is_introducer(bytes, i)
                && let Some((end, _)) = match_escape(s, i)
            {
                position = end;
                let escape = Segment::Escape(&s[i..end]);
                if i == start {
                    return Some(escape);
                }
                pending = Some(escape);
                return Some(Segment::Text(&s[start..i]));
            }
            i += 1;
        }
        position = bytes.len();
        (start < bytes.len()).then(|| Segment::Text(&s[start..]))
    })
}

fn has_escape(s: &str) -> bool {
    s.as_bytes().contains(&ESC) || s.contains('\u{9b}')
}

/// Visible width, ignoring escape sequences.
fn width_of(s: &str) -> usize {
    if !has_escape(s) {
        return plain_width(s);
    }
    let mut plain = String::with_capacity(s.len());
    for segment in segments(s) {
        if let Segment::Text(text) = segment {
            plain.push_str(text);
        }
    }
    plain_width(&plain)
}

/// Compose characters, but never across an escape sequence.
fn normalize(s: &str) -> Cow<'_, str> {
    if s.is_ascii() || is_nfc_quick(s.chars()) == IsNormalized::Yes {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for segment in segments(s) {
        match segment {
            Segment::Text(text) => out.extend(text.nfc()),
            Segment::Escape(escape) => out.push_str(escape),
        }
    }
    Cow::Owned(out)
}

fn expand_tabs(line: &str) -> Cow<'_, str> {
    if !line.contains('\t') {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len() + 8);
    let mut column = 0;
    let mut since_tab = String::new();
    for segment in segments(line) {
        match segment {
            Segment::Escape(escape) => out.push_str(escape),
            Segment::Text(text) => {
                for (i, part) in text.split('\t').enumerate() {
                    if i > 0 {
                        column += plain_width(&since_tab);
                        since_tab.clear();
                        let spaces = TAB_SIZE - column % TAB_SIZE;
                        out.extend(std::iter::repeat_n(' ', spaces));
                        column += spaces;
                    }
                    out.push_str(part);
                    since_tab.push_str(part);
                }
            }
        }
    }
    Cow::Owned(out)
}

/// Rows of the line being wrapped, joined with `\n`.
struct Rows {
    text: String,
    last_start: usize,
    /// Visible width of the last row.
    width: usize,
}

impl Rows {
    fn break_row(&mut self) {
        self.text.push('\n');
        self.last_start = self.text.len();
        self.width = 0;
    }

    fn last(&self) -> &str {
        &self.text[self.last_start..]
    }

    /// Append a word that may not fit, breaking it wherever a row is full.
    fn push_broken(&mut self, word: &str, columns: f64) {
        let mut tokens = word_tokens(word).peekable();
        while let Some((token, width)) = tokens.next() {
            if width > 0 && self.width > 0 && (self.width + width) as f64 > columns {
                self.break_row();
            }
            self.text.push_str(token);
            self.width += width;
            if self.width as f64 == columns && tokens.peek().is_some() {
                self.break_row();
            }
        }

        // A last row with nothing visible belongs to the row above.
        if self.width == 0 && !self.last().is_empty() && self.last_start > 0 {
            self.text.remove(self.last_start - 1);
            self.last_start = self.text[..self.last_start - 1].rfind('\n').map_or(0, |i| i + 1);
        }
        self.width = width_of(self.last());
    }
}

/// Grapheme clusters with their widths; escape sequences are kept whole and take no room.
fn word_tokens(word: &str) -> impl Iterator<Item = (&str, usize)> {
    segments(word).flat_map(|segment| {
        let (text, escape) = match segment {
            Segment::Text(text) => (text, None),
            Segment::Escape(escape) => ("", Some((escape, 0))),
        };
        escape.into_iter().chain(graphemes(text).map(|g| (g, grapheme_width(g))))
    })
}

fn wrap_line(line: &str, columns: f64, mode: WrapMode, out: &mut String) {
    let escapes = has_escape(line);
    if mode == WrapMode::None || (!escapes && is_printable_ascii(line) && line.len() as f64 <= columns) {
        out.push_str(line);
        return;
    }

    let mut rows = Rows { text: String::with_capacity(line.len() + 16), last_start: 0, width: 0 };
    for (i, word) in words(line, escapes).enumerate() {
        if i > 0 {
            if rows.width as f64 >= columns {
                rows.break_row();
            }
            rows.text.push(' ');
            rows.width += 1;
        }

        let width = width_of(word);
        if mode == WrapMode::Word && width as f64 > columns {
            // Start on this row only if that doesn't cost an extra break.
            let remaining = columns - rows.width as f64;
            let from_here = 1.0 + ((width as f64 - remaining - 1.0) / columns).floor();
            let from_next = ((width as f64 - 1.0) / columns).floor();
            if from_next < from_here {
                rows.break_row();
            }
            rows.push_broken(word, columns);
            continue;
        }

        let overflows = |rows: &Rows| (rows.width + width) as f64 > columns;
        if overflows(&rows) && rows.width > 0 && width > 0 {
            if mode == WrapMode::Character && (rows.width as f64) < columns {
                rows.push_broken(word, columns);
                continue;
            }
            rows.break_row();
        }
        if overflows(&rows) && mode == WrapMode::Character {
            rows.push_broken(word, columns);
            continue;
        }
        rows.text.push_str(word);
        rows.width += width;
    }

    if escapes && rows.text.contains('\n') {
        isolate_styles(&rows.text, out);
    } else {
        out.push_str(&rows.text);
    }
}

/// Split on spaces, except those inside escape sequences.
fn words(line: &str, escapes: bool) -> impl Iterator<Item = &str> {
    let mut start = Some(0);
    std::iter::from_fn(move || {
        let from = start?;
        let mut i = from;
        let bytes = line.as_bytes();
        while i < bytes.len() {
            if escapes
                && is_introducer(bytes, i)
                && let Some((end, _)) = match_escape(line, i)
            {
                i = end;
                continue;
            }
            if bytes[i] == b' ' {
                start = Some(i + 1);
                return Some(&line[from..i]);
            }
            i += 1;
        }
        start = None;
        Some(&line[from..])
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Foreground,
    Background,
    UnderlineColor,
    Modifier(u32),
}

#[derive(Clone)]
struct ActiveStyle {
    family: Family,
    open: String,
    close: u32,
}

/// Closing code of a text modifier such as bold.
fn modifier_close(code: u32) -> Option<u32> {
    Some(match code {
        1 | 2 => 22,
        3 => 23,
        4 => 24,
        7 => 27,
        8 => 28,
        9 => 29,
        53 => 55,
        _ => return None,
    })
}

struct SgrToken {
    code: u32,
    open: String,
    has_arguments: bool,
}

fn parse_sgr(parameters: &str) -> Vec<SgrToken> {
    let parameters: Vec<&str> = parameters.split(';').collect();
    let number = |i: usize| parameters.get(i).and_then(|p| parse_leading_int(p));
    let mut tokens = Vec::with_capacity(parameters.len());
    let mut i = 0;
    while i < parameters.len() {
        let parameter = parameters[i];
        i += 1;
        if parameter.contains(':') {
            tokens.extend(parse_colon_color(parameter));
            continue;
        }
        let code = if parameter.is_empty() { Some(0) } else { parse_leading_int(parameter) };
        let Some(code) = code else { continue };
        if !matches!(code, 38 | 48 | 58) {
            tokens.push(SgrToken { code, open: code.to_string(), has_arguments: false });
            continue;
        }
        match (number(i), number(i + 1), number(i + 2), number(i + 3)) {
            (Some(5), Some(index), ..) => {
                tokens.push(SgrToken { code, open: format!("{code};5;{index}"), has_arguments: true });
                i += 2;
            }
            (Some(2), Some(r), Some(g), Some(b)) => {
                tokens.push(SgrToken { code, open: format!("{code};2;{r};{g};{b}"), has_arguments: true });
                i += 4;
            }
            _ => break,
        }
    }
    tokens
}

/// JavaScript's `Number.parseInt(s, 10)` for strings of digits and separators.
fn parse_leading_int(s: &str) -> Option<u32> {
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| s[..digits].parse().unwrap_or(u32::MAX))
}

fn parse_colon_color(parameter: &str) -> Option<SgrToken> {
    let parts: Vec<&str> = parameter.split(':').collect();
    let is_digits = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let code = parse_leading_int(parts[0]).filter(|code| matches!(code, 38 | 48 | 58))?;
    let is_valid = match (parse_leading_int(parts[1]), parts.len()) {
        (Some(5), 3) => is_digits(&parts[2]),
        (Some(2), 5) => parts[2..].iter().all(is_digits),
        (Some(2), 6) => parts[3..].iter().all(is_digits) && (parts[2].is_empty() || is_digits(&parts[2])),
        _ => false,
    };
    is_valid.then(|| SgrToken { code, open: parameter.to_owned(), has_arguments: true })
}

/// Returns whether `code` was a reset.
fn apply_reset(code: u32, styles: &mut Vec<ActiveStyle>) -> bool {
    let family = match code {
        0 => {
            styles.clear();
            return true;
        }
        39 => Family::Foreground,
        49 => Family::Background,
        59 => Family::UnderlineColor,
        22 | 23 | 24 | 27 | 28 | 29 | 55 => {
            styles.retain(|s| !(matches!(s.family, Family::Modifier(_)) && s.close == code));
            return true;
        }
        _ => return false,
    };
    styles.retain(|s| s.family != family);
    true
}

fn apply_sgr(parameters: &str, styles: &mut Vec<ActiveStyle>) {
    for token in parse_sgr(parameters) {
        if apply_reset(token.code, styles) {
            continue;
        }
        let (family, close) = match token.code {
            30..=37 | 90..=97 => (Family::Foreground, 39),
            40..=47 | 100..=107 => (Family::Background, 49),
            38 if token.has_arguments => (Family::Foreground, 39),
            48 if token.has_arguments => (Family::Background, 49),
            58 if token.has_arguments => (Family::UnderlineColor, 59),
            code => match modifier_close(code) {
                Some(close) => (Family::Modifier(code), close),
                None => continue,
            },
        };
        styles.retain(|s| s.family != family);
        styles.push(ActiveStyle { family, open: token.open, close });
    }
}

/// Close active styles and links before every row break and reopen them after it.
fn isolate_styles(rows: &str, out: &mut String) {
    let bytes = rows.as_bytes();
    let mut styles: Vec<ActiveStyle> = Vec::new();
    let mut link: Option<(&str, &str)> = None;
    let mut copied = 0;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] != b'\n' {
            match is_introducer(bytes, i).then(|| match_escape(rows, i)).flatten() {
                Some((end, escape)) => {
                    match escape {
                        Escape::Sgr(parameters) => apply_sgr(parameters, &mut styles),
                        Escape::Link { parameters, uri } => {
                            link = (!uri.is_empty()).then_some((parameters, uri));
                        }
                        Escape::Other => {}
                    }
                    i = end;
                }
                None => i += 1,
            }
            continue;
        }

        out.push_str(&rows[copied..i]);
        // An empty row never reopened anything, so there is nothing to close.
        if i > copied {
            if link.is_some() {
                out.push_str("\x1b]8;;\x07");
            }
            for style in styles.iter().rev() {
                let _ = write!(out, "\x1b[{}m", style.close);
            }
        }
        out.push('\n');
        i += 1;
        copied = i;

        if i < bytes.len() && bytes[i] != b'\n' {
            // Skip reopening styles that the row resets before showing anything.
            let mut opening = styles.clone();
            let mut next = i;
            while next < bytes.len() && is_introducer(bytes, next) {
                let Some((end, escape)) = match_escape(rows, next) else { break };
                if let Escape::Sgr(parameters) = escape {
                    for token in parse_sgr(parameters) {
                        apply_reset(token.code, &mut opening);
                    }
                }
                next = end;
            }
            for style in &opening {
                let _ = write!(out, "\x1b[{}m", style.open);
            }
            if let Some((parameters, uri)) = link {
                let _ = write!(out, "\x1b]8;{parameters};{uri}\x07");
            }
        }
    }
    out.push_str(&rows[copied..]);
}
