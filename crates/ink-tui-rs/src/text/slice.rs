//! Port of `slice-ansi` 10.

use std::borrow::Cow;

use super::unicode::first_grapheme;
use super::width::string_width;
use super::{BEL, ESC, c1_at, is_printable_ascii};

#[derive(Clone, Debug)]
enum Fragment<'a> {
    Reset,
    End(u32),
    Start { code: Cow<'a, str>, end: u32 },
}

#[derive(Clone, Debug)]
enum Token<'a> {
    Sgr {
        code: &'a str,
        fragments: Vec<Fragment<'a>>,
    },
    Link {
        code: &'a str,
        opens: bool,
        close_prefix: &'static str,
        terminator: &'a str,
    },
    Control(&'a str),
    Text(&'a str),
    /// A grapheme cluster, with the raw parts it was split into by escape codes, if any.
    Character {
        value: Cow<'a, str>,
        width: usize,
        parts: Vec<Token<'a>>,
    },
}

/// The columns `start..end` of a styled string, with styles and links opened and closed as needed.
pub fn slice_ansi(s: &str, start: usize, end: usize) -> String {
    if end <= start || s.is_empty() {
        return String::new();
    }
    if is_printable_ascii(s) {
        return s[start.min(s.len())..end.min(s.len())].to_owned();
    }

    let mut output = SliceOutput::default();
    let mut position = 0;
    for token in tokenize(s, end) {
        let is_past_end = position >= end;
        if let Token::Character { width, .. } = token {
            if is_past_end || position + width > end {
                output.discard_pending();
                break;
            }
            if position >= start {
                output.begin();
            }
            output.write(&token, false);
            position += width;
        } else {
            output.write(&token, is_past_end);
        }
    }
    output.finish()
}

#[derive(Clone, Copy)]
struct Link<'a> {
    state: LinkState,
    code: &'a str,
    close_prefix: &'static str,
    terminator: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkState {
    /// Opened before the slice starts.
    Inherited,
    /// Written at this output index, with no text inside it yet.
    Pending(usize),
    Visible,
}

struct Checkpoint<'a> {
    output_len: usize,
    styles: Vec<(u32, String)>,
    link: Option<Link<'a>>,
}

#[derive(Default)]
struct SliceOutput<'a> {
    is_emitting: bool,
    /// Active styles by closing code, in the order they were opened.
    styles: Vec<(u32, String)>,
    link: Option<Link<'a>>,
    checkpoint: Option<Checkpoint<'a>>,
    output: Vec<Cow<'a, str>>,
}

impl<'a> SliceOutput<'a> {
    fn begin(&mut self) {
        if self.is_emitting {
            return;
        }
        self.is_emitting = true;
        self.output.extend(self.styles.iter().map(|(_, code)| Cow::Owned(code.clone())));
        if let Some(link) = self.link {
            self.open_link(link);
        }
    }

    fn write(&mut self, token: &Token<'a>, is_past_end: bool) {
        match token {
            Token::Sgr { code, fragments } => self.write_sgr(code, fragments, is_past_end),
            &Token::Link { code, opens, close_prefix, terminator } => {
                let link = Link { state: LinkState::Inherited, code, close_prefix, terminator };
                self.write_link(link, opens, is_past_end);
            }
            Token::Control(code) => {
                if !is_past_end && self.is_emitting {
                    self.output.push(Cow::Borrowed(code));
                }
            }
            Token::Text(value) => self.write_text(Cow::Borrowed(value)),
            Token::Character { value, parts, .. } if parts.is_empty() => self.write_text(value.clone()),
            Token::Character { parts, .. } => {
                for part in parts {
                    self.write(part, false);
                }
            }
        }
    }

    fn write_text(&mut self, value: Cow<'a, str>) {
        if !self.is_emitting {
            return;
        }
        self.output.push(value);
        self.checkpoint = None;
        if let Some(link) = &mut self.link
            && matches!(link.state, LinkState::Pending(_))
        {
            link.state = LinkState::Visible;
        }
    }

    fn write_sgr(&mut self, code: &'a str, fragments: &[Fragment<'a>], is_past_end: bool) {
        let has_start = fragments.iter().any(|f| matches!(f, Fragment::Start { .. }));
        if is_past_end {
            let closes = fragments.iter().any(|fragment| match fragment {
                Fragment::Reset => !self.styles.is_empty(),
                Fragment::End(end) => self.styles.iter().any(|(e, _)| e == end),
                Fragment::Start { .. } => false,
            });
            if has_start || !closes {
                return;
            }
        }

        if has_start && self.checkpoint.is_none() && self.is_emitting {
            self.checkpoint = Some(Checkpoint {
                output_len: self.output.len(),
                styles: self.styles.clone(),
                link: self.link,
            });
        }

        for fragment in fragments {
            match fragment {
                Fragment::Reset => self.styles.clear(),
                Fragment::End(end) => self.styles.retain(|(e, _)| e != end),
                Fragment::Start { code, end } => {
                    self.styles.retain(|(e, _)| e != end);
                    self.styles.push((*end, code.clone().into_owned()));
                }
            }
        }
        if self.is_emitting {
            self.output.push(Cow::Borrowed(code));
        }
    }

    fn open_link(&mut self, link: Link<'a>) {
        let state = if self.is_emitting {
            let index = self.output.len();
            self.output.push(Cow::Borrowed(link.code));
            LinkState::Pending(index)
        } else {
            LinkState::Inherited
        };
        self.link = Some(Link { state, ..link });
    }

    fn settle_link(&mut self) {
        let Some(link) = self.link.take() else { return };
        match link.state {
            LinkState::Visible => {
                self.output.push(Cow::Owned(format!("{}{}", link.close_prefix, link.terminator)));
            }
            // A blank entry keeps later indexes valid.
            LinkState::Pending(index) => self.output[index] = Cow::Borrowed(""),
            LinkState::Inherited => {}
        }
    }

    fn write_link(&mut self, link: Link<'a>, opens: bool, is_past_end: bool) {
        if is_past_end && (opens || self.link.is_none()) {
            return;
        }
        if opens {
            // Links don't nest: a new one replaces the active one.
            self.settle_link();
            self.open_link(link);
            return;
        }
        if matches!(self.link, Some(Link { state: LinkState::Pending(_), .. })) {
            self.settle_link();
            return;
        }
        self.link = None;
        if self.is_emitting {
            self.output.push(Cow::Borrowed(link.code));
        }
    }

    /// Drop styles and links that were opened after the last visible text.
    fn discard_pending(&mut self) {
        if !matches!(self.link, Some(Link { state: LinkState::Visible, .. })) {
            self.settle_link();
        }
        if let Some(checkpoint) = self.checkpoint.take() {
            self.output.truncate(checkpoint.output_len);
            self.styles = checkpoint.styles;
            self.link = checkpoint.link;
        }
    }

    fn finish(mut self) -> String {
        if !self.is_emitting {
            return String::new();
        }
        self.settle_link();
        let mut out = self.output.concat();
        for (end, _) in self.styles.iter().rev() {
            out.push_str(&format!("\x1b[{end}m"));
        }
        out
    }
}

/// Closing code of an opening SGR code, from `ansi-styles` 7.
fn end_code(code: u32) -> Option<u32> {
    Some(match code {
        1 | 2 => 22,
        3 => 23,
        4 => 24,
        7 => 27,
        8 => 28,
        9 => 29,
        53 => 55,
        30..=37 | 90..=97 => 39,
        40..=47 | 100..=107 => 49,
        58 => 59,
        _ => return None,
    })
}

fn is_end_code(code: u32) -> bool {
    matches!(code, 22 | 23 | 24 | 27 | 28 | 29 | 39 | 49 | 55 | 59)
}

fn sgr_fragments(code: &str) -> Vec<Fragment<'_>> {
    let prefix = if code.starts_with('\u{9b}') { "\u{9b}" } else { "\x1b[" };
    let body = &code[prefix.len()..code.len() - 1];
    let raw: Vec<&str> = body.split(';').collect();
    let number = |i: usize| {
        let s = *raw.get(i)?;
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0).then(|| s[..digits].parse::<u32>().unwrap_or(u32::MAX))
    };

    let mut fragments = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let parsed = if raw[i].is_empty() { Some(0) } else { number(i) };
        let Some(value) = parsed else {
            i += 1;
            continue;
        };
        if value == 0 || is_end_code(value) {
            fragments.push(if value == 0 { Fragment::Reset } else { Fragment::End(value) });
            i += 1;
            continue;
        }

        let extended = match value {
            38 => Some(39),
            48 => Some(49),
            58 => Some(59),
            _ => None,
        };
        let mut len = 1;
        if extended.is_some() && !raw[i].contains(':') {
            let color_len = match number(i + 1) {
                Some(5) => 3,
                Some(2) => 5,
                _ => 1,
            };
            if i + color_len <= raw.len() {
                len = color_len;
            }
        }
        let start = if raw.len() == len {
            Cow::Borrowed(code)
        } else {
            Cow::Owned(format!("{prefix}{}m", raw[i..i + len].join(";")))
        };
        fragments
            .push(Fragment::Start { code: start, end: extended.or_else(|| end_code(value)).unwrap_or(0) });
        i += len;
    }
    if fragments.is_empty() {
        fragments.push(Fragment::Reset);
    }
    fragments
}

/// Parse the escape code at `start`, returning it with the byte index after it.
fn parse_escape(s: &str, start: usize) -> Option<(Token<'_>, usize)> {
    let bytes = s.as_bytes();
    // `ESC` followed by 0x40..=0x5F is the 7-bit form of the C1 control 0x80..=0x9F.
    let command = match c1_at(bytes, start) {
        Some(c1) => c1,
        None if bytes[start] == ESC => bytes.get(start + 1).filter(|b| b.is_ascii())?.wrapping_add(0x40),
        None => return None,
    };
    let body = start + 2;
    match command {
        0x9c => Some((Token::Control(&s[start..body]), body)),
        0x90 | 0x98 | 0x9d | 0x9e | 0x9f => Some(parse_control_string(s, start, command == 0x9d)),
        0x9b => Some(parse_csi(s, start)),
        _ => None,
    }
}

fn parse_control_string(s: &str, start: usize, is_osc: bool) -> (Token<'_>, usize) {
    let bytes = s.as_bytes();
    for i in start + 2..bytes.len() {
        let terminator_len = match bytes[i] {
            BEL if is_osc => 1,
            ESC if bytes.get(i + 1) == Some(&b'\\') => 2,
            _ if c1_at(bytes, i) == Some(0x9c) => 2,
            _ => continue,
        };
        let end = i + terminator_len;
        return (link_or_control(&s[start..end], terminator_len), end);
    }
    (Token::Control(&s[start..]), s.len())
}

fn link_or_control(code: &str, terminator_len: usize) -> Token<'_> {
    let content_end = code.len() - terminator_len;
    let (prefix, close_prefix) =
        if code.starts_with("\x1b]8;") { ("\x1b]8;", "\x1b]8;;") } else { ("\u{9d}8;", "\u{9d}8;;") };
    let uri_start = code.strip_prefix(prefix).and_then(|rest| rest.find(';')).map(|i| prefix.len() + i);
    match uri_start {
        Some(uri_start) if uri_start < content_end => Token::Link {
            code,
            opens: uri_start + 1 != content_end,
            close_prefix,
            terminator: &code[content_end..],
        },
        _ => Token::Control(code),
    }
}

fn parse_csi(s: &str, start: usize) -> (Token<'_>, usize) {
    let bytes = s.as_bytes();
    for i in start + 2..bytes.len() {
        match bytes[i] {
            0x20..=0x3f => {}
            0x40..=0x7e => {
                let code = &s[start..=i];
                let is_sgr = bytes[i] == b'm' && bytes[start + 2..i].iter().all(|b| matches!(b, b'0'..=b';'));
                let token = if is_sgr {
                    Token::Sgr { code, fragments: sgr_fragments(code) }
                } else {
                    Token::Control(code)
                };
                return (token, i + 1);
            }
            _ => return (Token::Control(&s[start..i]), i),
        }
    }
    (Token::Control(&s[start..]), s.len())
}

/// Split into grapheme clusters and escape codes, stopping once `end` columns are covered.
fn tokenize(s: &str, end: usize) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut columns = 0;
    // The last cluster and where it ended.
    let mut previous: Option<(&str, usize)> = None;
    while i < s.len() {
        while i < s.len() {
            let Some((token, next)) = parse_escape(s, i) else { break };
            tokens.push(token);
            i = next;
        }
        if i == s.len() {
            break;
        }

        let grapheme = first_grapheme(&s[i..]);
        let follows_escape = previous.is_none_or(|(_, end)| i > end) && i > 0;
        // An escape code inside a cluster needs the text segmented without the codes.
        if follows_escape && splits_cluster(s, i, previous.map(|(grapheme, _)| grapheme), grapheme) {
            return tokenize_across_escapes(s, end);
        }
        if previous.is_some() && columns >= end {
            break;
        }

        let width = string_width(grapheme);
        tokens.push(Token::Character { value: Cow::Borrowed(grapheme), width, parts: Vec::new() });
        i += grapheme.len();
        columns += width;
        previous = Some((grapheme, i));
    }
    tokens
}

/// Whether the cluster at `i` really continues the escape code before it or the previous cluster.
fn splits_cluster(s: &str, i: usize, previous: Option<&str>, grapheme: &str) -> bool {
    if grapheme.as_bytes()[0].is_ascii() {
        return previous == Some("\r") && grapheme == "\n";
    }
    let joins = |left: &str| first_grapheme(&format!("{left}{grapheme}")).len() > left.len();
    let code_end = s[..i].chars().next_back().filter(char::is_ascii);
    code_end.is_some_and(|c| joins(c.encode_utf8(&mut [0; 4]))) || previous.is_some_and(joins)
}

fn tokenize_across_escapes(s: &str, end: usize) -> Vec<Token<'_>> {
    // Raw characters carry the index where they end in the text without escape codes.
    let mut raw: Vec<(Token<'_>, usize)> = Vec::new();
    let mut visible = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if let Some((token, next)) = parse_escape(s, i) {
            raw.push((token, 0));
            i = next;
            continue;
        }
        let next = i + s[i..].chars().next().map_or(1, char::len_utf8);
        visible.push_str(&s[i..next]);
        raw.push((Token::Text(&s[i..next]), visible.len()));
        i = next;
    }

    let mut tokens = Vec::new();
    let mut raw = raw.into_iter().peekable();
    let mut offset = 0;
    let mut columns = 0;
    while offset < visible.len() {
        let grapheme = first_grapheme(&visible[offset..]);
        while let Some((token, _)) = raw.next_if(|(token, _)| !matches!(token, Token::Text(_))) {
            tokens.push(token);
        }
        if offset > 0 && columns >= end {
            return tokens;
        }
        offset += grapheme.len();
        let mut parts = Vec::new();
        for (token, visible_end) in raw.by_ref() {
            parts.push(token);
            if visible_end == offset {
                break;
            }
        }
        let width = string_width(grapheme);
        columns += width;
        tokens.push(Token::Character { value: Cow::Owned(grapheme.to_owned()), width, parts });
    }
    tokens.extend(raw.map(|(token, _)| token));
    tokens
}
