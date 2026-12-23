//! Port of Ink's `sanitize-ansi`: keeps styles and links, drops everything that would move the
//! cursor or otherwise break the layout.

use std::borrow::Cow;

use super::tokenizer::{AnsiToken, has_ansi_control_characters, tokenize_ansi};
use super::unicode::is_mark;

/// Terminals print nothing for these, so they must not count as text. Tabs and newlines do.
fn is_stripped_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\n')
}

fn strip_controls(text: &str) -> Cow<'_, str> {
    if text.contains(is_stripped_control) {
        Cow::Owned(text.replace(is_stripped_control, ""))
    } else {
        Cow::Borrowed(text)
    }
}

/// Rewrite colon sub-parameters into the semicolon form the rest of the pipeline understands.
/// Underline styles become a plain underline, and anything else with colons is dropped.
fn normalize_parameter(parameter: &str) -> Option<Cow<'_, str>> {
    let mut parts: Vec<&str> = parameter.split(':').collect();
    match (parts[0], parts.len()) {
        (_, 1) => Some(Cow::Borrowed(parameter)),
        ("4", _) => Some(Cow::Borrowed(if matches!(parts[1], "0" | "") { "24" } else { "4" })),
        ("38" | "48", 3) if parts[1] == "5" => Some(Cow::Owned(parts.join(";"))),
        ("38" | "48", 5 | 6) if parts[1] == "2" => {
            // An empty or default color space id can be left out.
            if parts.len() == 6 {
                if !matches!(parts[2], "" | "0") {
                    return None;
                }
                parts.remove(2);
            }
            Some(Cow::Owned(parts.join(";")))
        }
        _ => None,
    }
}

pub fn sanitize_ansi(text: &str) -> Cow<'_, str> {
    if !has_ansi_control_characters(text) {
        return strip_controls(text);
    }

    let mut out = String::with_capacity(text.len());
    // Styles wait until after combining marks, which share the cell of the character before them.
    let mut pending_styles = String::new();
    for token in tokenize_ansi(text) {
        match token {
            AnsiToken::Text(text) => {
                let text = strip_controls(text);
                let body = text.trim_start_matches(is_mark);
                out.push_str(&text[..text.len() - body.len()]);
                if !body.is_empty() {
                    out.push_str(&pending_styles);
                    pending_styles.clear();
                    out.push_str(body);
                }
            }
            AnsiToken::Osc(value) => {
                out.push_str(&pending_styles);
                pending_styles.clear();
                out.push_str(value);
            }
            AnsiToken::Csi { parameters, intermediates: "", final_char: 'm', .. }
                if parameters.bytes().all(|b| matches!(b, b'0'..=b';')) =>
            {
                let parameters: Vec<_> = parameters.split(';').filter_map(normalize_parameter).collect();
                if !parameters.is_empty() {
                    pending_styles.push_str("\x1b[");
                    pending_styles.push_str(&parameters.join(";"));
                    pending_styles.push('m');
                }
            }
            _ => {}
        }
    }
    out.push_str(&pending_styles);
    Cow::Owned(out)
}
