//! Port of Ink's `parse-keypress`: finds out which key a sequence stands for.

use std::borrow::Cow;

use super::kitty::modifiers;
use crate::text::unicode::{is_invisible, is_mark};

/// What happened to a key. Only terminals with the kitty keyboard protocol tell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyEventType {
    /// The key went down.
    Press,
    /// The key is held.
    Repeat,
    /// The key went up.
    Release,
}

/// A key as the terminal sent it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Keypress {
    /// Empty for sequences that don't stand for a known key.
    pub name: Cow<'static, str>,
    /// Ctrl was held.
    pub ctrl: bool,
    /// Alt was held.
    pub meta: bool,
    /// Shift was held.
    pub shift: bool,
    /// The Super key was held.
    pub super_: bool,
    /// The Hyper key was held.
    pub hyper: bool,
    /// Caps Lock was on.
    pub caps_lock: bool,
    /// Num Lock was on.
    pub num_lock: bool,
    /// What the terminal sent.
    pub sequence: String,
    /// The sequence without `ESC` and modifiers, for function keys.
    pub code: Option<String>,
    /// What happened to the key, if the terminal tells.
    pub event_type: Option<KeyEventType>,
    /// Sent with the kitty keyboard protocol.
    pub is_kitty_protocol: bool,
    /// Whether the key produces text. Only set for the kitty protocol, like `text`.
    pub is_printable: bool,
    /// The text that the key types.
    pub text: Option<String>,
}

impl Keypress {
    /// Whether the key went up.
    pub fn is_release(&self) -> bool {
        self.event_type == Some(KeyEventType::Release)
    }

    /// Keys with a name that isn't what they type.
    pub fn is_non_alphanumeric(&self) -> bool {
        self.name == "backspace" || KEY_NAMES.iter().any(|(_, name)| *name == self.name)
    }

    fn with_kitty_modifiers(mut self, modifier: Option<u32>, event: Option<u32>) -> Self {
        let bits = modifier.map_or(0, |modifier| modifier.saturating_sub(1));
        let has = |bit| bits & bit != 0;
        self.ctrl = has(modifiers::CTRL);
        self.shift = has(modifiers::SHIFT);
        self.meta = has(modifiers::META | modifiers::ALT);
        self.super_ = has(modifiers::SUPER);
        self.hyper = has(modifiers::HYPER);
        self.caps_lock = has(modifiers::CAPS_LOCK);
        self.num_lock = has(modifiers::NUM_LOCK);
        self.event_type = Some(match event {
            Some(3) => KeyEventType::Release,
            Some(2) => KeyEventType::Repeat,
            _ => KeyEventType::Press,
        });
        self.is_kitty_protocol = true;
        self
    }
}

const KEY_NAMES: &[(&str, &str)] = &[
    // xterm and gnome: ESC O letter
    ("OP", "f1"),
    ("OQ", "f2"),
    ("OR", "f3"),
    ("OS", "f4"),
    // With modifiers: ESC [ 1 ; 5 P
    ("[P", "f1"),
    ("[Q", "f2"),
    ("[R", "f3"),
    ("[S", "f4"),
    // xterm and rxvt: ESC [ number ~
    ("[11~", "f1"),
    ("[12~", "f2"),
    ("[13~", "f3"),
    ("[14~", "f4"),
    // Cygwin
    ("[[A", "f1"),
    ("[[B", "f2"),
    ("[[C", "f3"),
    ("[[D", "f4"),
    ("[[E", "f5"),
    ("[15~", "f5"),
    ("[17~", "f6"),
    ("[18~", "f7"),
    ("[19~", "f8"),
    ("[20~", "f9"),
    ("[21~", "f10"),
    ("[23~", "f11"),
    ("[24~", "f12"),
    ("[A", "up"),
    ("[B", "down"),
    ("[C", "right"),
    ("[D", "left"),
    ("[E", "clear"),
    ("[F", "end"),
    ("[H", "home"),
    ("OA", "up"),
    ("OB", "down"),
    ("OC", "right"),
    ("OD", "left"),
    ("OE", "clear"),
    ("OF", "end"),
    ("OH", "home"),
    ("[1~", "home"),
    ("[2~", "insert"),
    ("[3~", "delete"),
    ("[4~", "end"),
    ("[5~", "pageup"),
    ("[6~", "pagedown"),
    // putty
    ("[[5~", "pageup"),
    ("[[6~", "pagedown"),
    // rxvt
    ("[7~", "home"),
    ("[8~", "end"),
    // rxvt with shift
    ("[a", "up"),
    ("[b", "down"),
    ("[c", "right"),
    ("[d", "left"),
    ("[e", "clear"),
    ("[2$", "insert"),
    ("[3$", "delete"),
    ("[5$", "pageup"),
    ("[6$", "pagedown"),
    ("[7$", "home"),
    ("[8$", "end"),
    // rxvt with ctrl
    ("Oa", "up"),
    ("Ob", "down"),
    ("Oc", "right"),
    ("Od", "left"),
    ("Oe", "clear"),
    ("[2^", "insert"),
    ("[3^", "delete"),
    ("[5^", "pageup"),
    ("[6^", "pagedown"),
    ("[7^", "home"),
    ("[8^", "end"),
    ("[Z", "tab"),
];

const SHIFT_CODES: &[&str] = &["[a", "[b", "[c", "[d", "[e", "[2$", "[3$", "[5$", "[6$", "[7$", "[8$", "[Z"];
const CTRL_CODES: &[&str] = &["Oa", "Ob", "Oc", "Od", "Oe", "[2^", "[3^", "[5^", "[6^", "[7^", "[8^"];

/// Kitty's function keys that end in `~`, by number.
fn kitty_number_key(number: u32) -> Option<&'static str> {
    Some(match number {
        2 => "insert",
        3 => "delete",
        5 => "pageup",
        6 => "pagedown",
        7 => "home",
        8 => "end",
        11 => "f1",
        12 => "f2",
        13 => "f3",
        14 => "f4",
        15 => "f5",
        17 => "f6",
        18 => "f7",
        19 => "f8",
        20 => "f9",
        21 => "f10",
        23 => "f11",
        24 => "f12",
        57427 => "clear",
        _ => return None,
    })
}

fn kitty_letter_key(letter: u8) -> Option<&'static str> {
    Some(match letter {
        b'A' => "up",
        b'B' => "down",
        b'C' => "right",
        b'D' => "left",
        b'E' => "clear",
        b'F' => "end",
        b'H' => "home",
        b'P' => "f1",
        b'Q' => "f2",
        b'S' => "f4",
        _ => return None,
    })
}

/// Kitty's names for keys without a character of their own, by code point.
fn kitty_named_key(code_point: u32) -> Option<&'static str> {
    const FUNCTION_KEYS: [&str; 23] = [
        "f13", "f14", "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24", "f25", "f26",
        "f27", "f28", "f29", "f30", "f31", "f32", "f33", "f34", "f35",
    ];
    const FROM_KEYPAD: [&str; 56] = [
        "kp0",
        "kp1",
        "kp2",
        "kp3",
        "kp4",
        "kp5",
        "kp6",
        "kp7",
        "kp8",
        "kp9",
        "kpdecimal",
        "kpdivide",
        "kpmultiply",
        "kpsubtract",
        "kpadd",
        // Keypad enter is treated like return.
        "",
        "kpequal",
        "kpseparator",
        "left",
        "right",
        "up",
        "down",
        "pageup",
        "pagedown",
        "home",
        "end",
        "insert",
        "delete",
        "",
        "mediaplay",
        "mediapause",
        "mediaplaypause",
        "mediareverse",
        "mediastop",
        "mediafastforward",
        "mediarewind",
        "mediatracknext",
        "mediatrackprevious",
        "mediarecord",
        "lowervolume",
        "raisevolume",
        "mutevolume",
        "leftshift",
        "leftcontrol",
        "leftalt",
        "leftsuper",
        "lefthyper",
        "leftmeta",
        "rightshift",
        "rightcontrol",
        "rightalt",
        "rightsuper",
        "righthyper",
        "rightmeta",
        "isoLevel3Shift",
        "isoLevel5Shift",
    ];
    let name = match code_point {
        27 => "escape",
        9 => "tab",
        127 => "backspace",
        57358 => "capslock",
        57359 => "scrolllock",
        57360 => "numlock",
        57361 => "printscreen",
        57362 => "pause",
        57363 => "menu",
        57376..=57398 => FUNCTION_KEYS[code_point as usize - 57376],
        57399..=57454 => FROM_KEYPAD[code_point as usize - 57399],
        _ => return None,
    };
    (!name.is_empty()).then_some(name)
}

/// Splits a sequence into numbers and what is between them.
struct Scanner<'a>(&'a str);

impl<'a> Scanner<'a> {
    fn eat(&mut self, prefix: char) -> bool {
        self.0.strip_prefix(prefix).map(|rest| self.0 = rest).is_some()
    }

    fn take_while(&mut self, matches: impl Fn(u8) -> bool) -> &'a str {
        let len = self.0.bytes().take_while(|&b| matches(b)).count();
        let (taken, rest) = self.0.split_at(len);
        self.0 = rest;
        taken
    }

    fn digits(&mut self) -> &'a str {
        self.take_while(|b| b.is_ascii_digit())
    }

    /// `None` without any digits. Numbers that are too large become the largest one.
    fn number(&mut self) -> Option<u32> {
        let digits = self.digits();
        (!digits.is_empty()).then(|| digits.parse().unwrap_or(u32::MAX))
    }
}

/// The parts of `CSI code [: alternates] ; modifiers [: event] ; text u`.
struct KittyKey<'a> {
    code_point: u32,
    modifiers: Option<u32>,
    event: Option<u32>,
    text: Option<&'a str>,
}

fn split_kitty_key(sequence: &str) -> Option<KittyKey<'_>> {
    let mut input = Scanner(sequence.strip_prefix("\x1b[")?);
    let mut key = KittyKey { code_point: input.number()?, modifiers: None, event: None, text: None };
    if input.eat(':') {
        input.digits();
        if input.eat(':') {
            input.number()?;
        }
    }
    if input.eat(';') {
        key.modifiers = input.number();
        if input.eat(':') {
            key.event = Some(input.number()?);
        }
        if input.eat(';') {
            let text = input.take_while(|b| b.is_ascii_digit() || b == b':');
            if text.is_empty() {
                return None;
            }
            key.text = Some(text);
        }
    }
    (input.0 == "u").then_some(key)
}

fn parse_kitty_key(sequence: &str) -> Option<Keypress> {
    let key = split_kitty_key(sequence)?;
    let code_point = if key.code_point == 57414 { 13 } else { key.code_point };
    let to_text = |code: u32| char::from_u32(code).unwrap_or('?').to_string();
    let mut text =
        key.text.map(|text| text.split(':').map(|code| to_text(code.parse().unwrap_or(u32::MAX))).collect());

    let char = char::from_u32(code_point);
    let (name, is_printable): (Cow<'static, str>, bool) = match (code_point, char) {
        // Not a character at all, so there is no way to know which key was pressed.
        (_, None) => {
            let key =
                Keypress { sequence: sequence.to_owned(), is_kitty_protocol: true, ..Default::default() };
            return Some(key);
        }
        (32, _) => ("space".into(), true),
        (13, _) => ("return".into(), true),
        (_, Some(char)) => match kitty_named_key(code_point) {
            Some(name) => (name.into(), false),
            // Control characters and codes reserved for keys without a name.
            None if matches!(code_point, 0..32 | 127..=159 | 57344..=63743) => ("".into(), false),
            None => (char.to_lowercase().to_string().into(), true),
        },
    };
    if is_printable && text.is_none() {
        text = char.map(String::from);
    }
    let keypress = Keypress {
        name,
        sequence: sequence.to_owned(),
        is_printable: is_printable || text.is_some(),
        text,
        ..Default::default()
    };
    Some(keypress.with_kitty_modifiers(key.modifiers, key.event))
}

/// Keys that keep their old sequence, with kitty's modifiers added: `CSI 1 ; modifiers [: event] A`.
fn parse_kitty_special_key(sequence: &str) -> Option<Keypress> {
    let mut input = Scanner(sequence.strip_prefix("\x1b[")?);
    let number = input.number()?;
    let (mut modifiers, mut event) = (None, None);
    if input.eat(';') {
        modifiers = Some(input.number()?);
        if input.eat(':') {
            event = Some(input.number()?);
        }
    }
    let name = match input.0.as_bytes() {
        b"~" => kitty_number_key(number),
        [letter] if number == 1 => kitty_letter_key(*letter),
        _ => None,
    }?;
    let keypress = Keypress { name: name.into(), sequence: sequence.to_owned(), ..Default::default() };
    Some(keypress.with_kitty_modifiers(modifiers, event))
}

/// The code and modifier of `ESC [ 1 ; 5 A` and similar sequences.
fn split_function_key(sequence: &str) -> Option<(String, u32)> {
    let mut input = Scanner(sequence.strip_prefix('\x1b')?);
    input.take_while(|b| b == 0x1b);
    let prefix = ["[[", "[", "O", "N"].into_iter().find(|prefix| input.0.starts_with(prefix))?;
    // `[[` can also be `[` followed by a sequence that starts with `[`, which no key has.
    input.0 = &input.0[prefix.len()..];

    let rest = input.0;
    if let Some(number) = Some(input.digits()).filter(|digits| !digits.is_empty()) {
        let modifier = if input.eat(';') { input.number() } else { Some(1) };
        if let (Some(modifier), Some(end @ (b'~' | b'^' | b'$'))) = (modifier, input.0.bytes().next()) {
            return Some((format!("{prefix}{number}{}", char::from(end)), modifier));
        }
    }
    let mut input = Scanner(rest.strip_prefix("1;").unwrap_or(rest));
    let modifier = input.number().unwrap_or(1);
    let letter = input.0.bytes().next().filter(u8::is_ascii_alphabetic)?;
    Some((format!("{prefix}{}", char::from(letter)), modifier))
}

/// Controls, format characters and private use characters, which no key types.
fn is_other(c: char) -> bool {
    c.is_control()
        || (is_invisible(c) && !is_mark(c))
        || matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}')
}

/// Find out which key `sequence` stands for.
pub fn parse_keypress(sequence: &str) -> Keypress {
    if let Some(key) = parse_kitty_key(sequence).or_else(|| parse_kitty_special_key(sequence)) {
        return key;
    }

    let mut key = Keypress { sequence: sequence.to_owned(), ..Default::default() };
    let is_escaped = sequence.len() > 1 && sequence.starts_with('\x1b');
    // What follows the `ESC` that Alt adds.
    let plain = if is_escaped { &sequence[1..] } else { sequence };
    let named = |mut key: Keypress, name: &'static str| {
        key.name = name.into();
        key.meta = is_escaped;
        key
    };
    match plain {
        "\r" => return named(key, "return"),
        "OM" | "\x1bOM" if is_escaped => {
            key.name = "return".into();
            key.sequence = "\r".to_owned();
            key.meta = sequence.len() == 4;
            return key;
        }
        "\n" if !is_escaped => return named(key, "enter"),
        "\t" => return named(key, "tab"),
        "\x08" | "\x7f" => return named(key, "backspace"),
        "\x1b" => return named(key, "escape"),
        " " => return named(key, "space"),
        "\0" => {
            key.ctrl = true;
            return named(key, "space");
        }
        _ => {}
    }

    let mut chars = plain.chars();
    if let (Some(char), None) = (chars.next(), chars.next()) {
        match char {
            '\x01'..='\x1f' => {
                let offset = if char <= '\x1a' { 96 } else { 64 };
                key.name = char::from(char as u8 + offset).to_string().into();
                key.ctrl = true;
                key.meta = is_escaped;
                return key;
            }
            // Alt and any other character, except for an incomplete sequence.
            _ if is_escaped => {
                if char != '[' && !is_other(char) {
                    key.name = char.to_lowercase().to_string().into();
                    key.meta = true;
                    key.shift = char.is_ascii_uppercase();
                    return key;
                }
            }
            '0'..='9' => key.name = "number".into(),
            'a'..='z' => key.name = char.to_string().into(),
            'A'..='Z' => {
                key.name = char.to_ascii_lowercase().to_string().into();
                key.shift = true;
            }
            _ => {}
        }
    }

    if let Some((code, modifier)) = split_function_key(sequence) {
        let modifier = modifier.saturating_sub(1);
        key.ctrl = modifier & 4 != 0 || CTRL_CODES.contains(&&*code);
        key.meta = sequence.starts_with("\x1b\x1b") || modifier & 10 != 0;
        key.shift = modifier & 1 != 0 || SHIFT_CODES.contains(&&*code);
        key.name = KEY_NAMES.iter().find(|(name, _)| *name == code).map_or("", |(_, name)| name).into();
        key.code = Some(code);
    }
    key
}
