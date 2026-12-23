//! Port of Ink's `ansi-tokenizer`: splits text into plain runs and complete control sequences.

use super::{BEL, ESC, c1_at, char_len};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnsiToken<'a> {
    Text(&'a str),
    Csi {
        value: &'a str,
        parameters: &'a str,
        intermediates: &'a str,
        final_char: char,
    },
    Esc {
        value: &'a str,
        intermediates: &'a str,
        final_char: char,
    },
    Osc(&'a str),
    Dcs(&'a str),
    Pm(&'a str),
    Apc(&'a str),
    Sos(&'a str),
    /// A string terminator with nothing to terminate.
    St(&'a str),
    C1(&'a str),
    /// The rest of the text after a malformed sequence, which callers drop as a whole.
    Invalid(&'a str),
}

impl AnsiToken<'_> {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Csi { .. } => "csi",
            Self::Esc { .. } => "esc",
            Self::Osc(_) => "osc",
            Self::Dcs(_) => "dcs",
            Self::Pm(_) => "pm",
            Self::Apc(_) => "apc",
            Self::Sos(_) => "sos",
            Self::St(_) => "st",
            Self::C1(_) => "c1",
            Self::Invalid(_) => "invalid",
        }
    }

    pub fn value(&self) -> &str {
        match self {
            Self::Csi { value, .. } | Self::Esc { value, .. } => value,
            Self::Text(value)
            | Self::Osc(value)
            | Self::Dcs(value)
            | Self::Pm(value)
            | Self::Apc(value)
            | Self::Sos(value)
            | Self::St(value)
            | Self::C1(value)
            | Self::Invalid(value) => value,
        }
    }
}

pub fn has_ansi_control_characters(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.contains(&ESC) || (!text.is_ascii() && (0..bytes.len()).any(|i| c1_at(bytes, i).is_some()))
}

/// What a sequence introducer led to.
enum Parsed<'a> {
    Token(AnsiToken<'a>, usize),
    /// Skip the introducer and go on.
    Ignore,
    Malformed,
}

pub fn tokenize_ansi(text: &str) -> Vec<AnsiToken<'_>> {
    if !has_ansi_control_characters(text) {
        return vec![AnsiToken::Text(text)];
    }

    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut text_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let parsed = match c1_at(bytes, i) {
            Some(c1) => parse_c1(text, i, c1),
            None if bytes[i] == ESC => parse_escape(text, i),
            None => {
                i += char_len(bytes[i]);
                continue;
            }
        };
        if i > text_start {
            tokens.push(AnsiToken::Text(&text[text_start..i]));
        }
        match parsed {
            Parsed::Token(token, end) => {
                tokens.push(token);
                i = end;
            }
            Parsed::Ignore => i += 1,
            Parsed::Malformed => {
                tokens.push(AnsiToken::Invalid(&text[i..]));
                return tokens;
            }
        }
        text_start = i;
    }
    if text_start < text.len() {
        tokens.push(AnsiToken::Text(&text[text_start..]));
    }
    tokens
}

fn parse_escape(text: &str, start: usize) -> Parsed<'_> {
    let bytes = text.as_bytes();
    let Some(&next) = bytes.get(start + 1) else { return Parsed::Malformed };
    match next {
        b'[' => parse_csi(text, start, start + 2),
        b']' => parse_control_string(text, start, true, AnsiToken::Osc),
        b'P' => parse_control_string(text, start, false, AnsiToken::Dcs),
        b'^' => parse_control_string(text, start, false, AnsiToken::Pm),
        b'_' => parse_control_string(text, start, false, AnsiToken::Apc),
        b'X' => parse_control_string(text, start, false, AnsiToken::Sos),
        _ => {
            let body = start + 1;
            let end = skip(bytes, body, |b| matches!(b, 0x20..=0x2f));
            match bytes.get(end) {
                Some(&b @ 0x30..=0x7e) => {
                    let token = AnsiToken::Esc {
                        value: &text[start..=end],
                        intermediates: &text[body..end],
                        final_char: char::from(b),
                    };
                    Parsed::Token(token, end + 1)
                }
                _ if end > body => Parsed::Malformed,
                _ => Parsed::Ignore,
            }
        }
    }
}

fn parse_c1(text: &str, start: usize, c1: u8) -> Parsed<'_> {
    match c1 {
        0x9b => parse_csi(text, start, start + 2),
        0x9d => parse_control_string(text, start, true, AnsiToken::Osc),
        0x90 => parse_control_string(text, start, false, AnsiToken::Dcs),
        0x9e => parse_control_string(text, start, false, AnsiToken::Pm),
        0x9f => parse_control_string(text, start, false, AnsiToken::Apc),
        0x98 => parse_control_string(text, start, false, AnsiToken::Sos),
        0x9c => Parsed::Token(AnsiToken::St(&text[start..start + 2]), start + 2),
        _ => Parsed::Token(AnsiToken::C1(&text[start..start + 2]), start + 2),
    }
}

fn parse_csi(text: &str, start: usize, body: usize) -> Parsed<'_> {
    let bytes = text.as_bytes();
    let parameters_end = skip(bytes, body, |b| matches!(b, 0x30..=0x3f));
    let end = skip(bytes, parameters_end, |b| matches!(b, 0x20..=0x2f));
    match bytes.get(end) {
        Some(&b @ 0x40..=0x7e) => {
            let token = AnsiToken::Csi {
                value: &text[start..=end],
                parameters: &text[body..parameters_end],
                intermediates: &text[parameters_end..end],
                final_char: char::from(b),
            };
            Parsed::Token(token, end + 1)
        }
        _ => Parsed::Malformed,
    }
}

/// `start` is the introducer, which takes two bytes in both its `ESC` and C1 form.
fn parse_control_string<'a>(
    text: &'a str,
    start: usize,
    ends_at_bell: bool,
    token: fn(&'a str) -> AnsiToken<'a>,
) -> Parsed<'a> {
    let bytes = text.as_bytes();
    let mut i = start + 2;
    while let Some(&b) = bytes.get(i) {
        let end = match b {
            BEL if ends_at_bell => i + 1,
            ESC => match bytes.get(i + 1) {
                Some(b'\\') => i + 2,
                // tmux escapes `ESC` in a payload as `ESC ESC`.
                Some(&ESC) => {
                    i += 2;
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            },
            _ if c1_at(bytes, i) == Some(0x9c) => i + 2,
            _ => {
                i += char_len(b);
                continue;
            }
        };
        return Parsed::Token(token(&text[start..end]), end);
    }
    Parsed::Malformed
}

fn skip(bytes: &[u8], from: usize, matches: impl Fn(u8) -> bool) -> usize {
    bytes[from..].iter().position(|&b| !matches(b)).map_or(bytes.len(), |n| from + n)
}
