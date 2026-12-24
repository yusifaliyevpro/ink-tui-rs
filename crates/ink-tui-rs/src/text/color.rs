//! Colors and text modifiers: port of `chalk` 6 and Ink's `colorize`.

use std::borrow::Cow;
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

use super::ESC;

/// How many colors the terminal supports.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ColorLevel {
    /// No colors.
    None = 0,
    /// The 16 basic colors.
    Basic = 1,
    /// The 256-color palette.
    Ansi256 = 2,
    /// All 16 million colors.
    TrueColor = 3,
}

const UNDETECTED: u8 = u8::MAX;
static LEVEL: AtomicU8 = AtomicU8::new(UNDETECTED);

/// The color support used for all output, detected from the environment on first use.
pub fn color_level() -> ColorLevel {
    if let Some(level) = THREAD_LEVEL.get() {
        return level;
    }
    match LEVEL.load(Ordering::Relaxed) {
        0 => ColorLevel::None,
        1 => ColorLevel::Basic,
        2 => ColorLevel::Ansi256,
        3 => ColorLevel::TrueColor,
        _ => {
            let level = crate::env::detect_color_level();
            set_color_level(level);
            level
        }
    }
}

thread_local! {
    static THREAD_LEVEL: Cell<Option<ColorLevel>> = const { Cell::new(None) };
}

pub(crate) fn set_thread_color_level(level: ColorLevel) {
    THREAD_LEVEL.set(Some(level));
}

/// Override the detected color support.
pub fn set_color_level(level: ColorLevel) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Foreground,
    Background,
}

/// A text or background color.
///
/// Converts from the strings Ink accepts: names (`"green"`, `"cyanBright"`), hex (`"#ff8800"`),
/// `"rgb(255, 136, 0)"` and `"ansi256(208)"`. Unknown strings become [`Color::Unset`], which leaves
/// text as it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Color {
    #[default]
    Unset,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    Gray,
    RedBright,
    GreenBright,
    YellowBright,
    BlueBright,
    MagentaBright,
    CyanBright,
    WhiteBright,
    Ansi256(u16),
    Rgb(u16, u16, u16),
}

/// Every color name with its color, for the macro's compile-time checks and error messages.
pub const COLOR_NAMES: &[(&str, Color)] = &[
    ("black", Color::Black),
    ("red", Color::Red),
    ("green", Color::Green),
    ("yellow", Color::Yellow),
    ("blue", Color::Blue),
    ("magenta", Color::Magenta),
    ("cyan", Color::Cyan),
    ("white", Color::White),
    ("blackBright", Color::Gray),
    ("gray", Color::Gray),
    ("grey", Color::Gray),
    ("redBright", Color::RedBright),
    ("greenBright", Color::GreenBright),
    ("yellowBright", Color::YellowBright),
    ("blueBright", Color::BlueBright),
    ("magentaBright", Color::MagentaBright),
    ("cyanBright", Color::CyanBright),
    ("whiteBright", Color::WhiteBright),
];

impl Color {
    pub fn parse(color: &str) -> Self {
        if let Some(&(_, named)) = COLOR_NAMES.iter().find(|(name, _)| *name == color) {
            return named;
        }
        if color.starts_with('#') {
            return parse_hex(color);
        }
        parse_ansi256(color).or_else(|| parse_rgb(color)).unwrap_or_default()
    }

    /// Foreground code of a basic color.
    fn basic_code(self) -> Option<u32> {
        Some(match self {
            Self::Black => 30,
            Self::Red => 31,
            Self::Green => 32,
            Self::Yellow => 33,
            Self::Blue => 34,
            Self::Magenta => 35,
            Self::Cyan => 36,
            Self::White => 37,
            Self::Gray => 90,
            Self::RedBright => 91,
            Self::GreenBright => 92,
            Self::YellowBright => 93,
            Self::BlueBright => 94,
            Self::MagentaBright => 95,
            Self::CyanBright => 96,
            Self::WhiteBright => 97,
            Self::Unset | Self::Ansi256(_) | Self::Rgb(..) => return None,
        })
    }

    /// The escape code that turns this color on, adapted to what the terminal supports.
    pub fn open_code(self, layer: Layer, level: ColorLevel) -> Option<String> {
        let offset = if layer == Layer::Background { 10 } else { 0 };
        if self == Self::Unset || level == ColorLevel::None {
            return None;
        }
        if let Some(code) = self.basic_code() {
            return Some(format!("\x1b[{}m", code + offset));
        }
        let extended = 38 + offset;
        Some(match (self, level) {
            (Self::Rgb(r, g, b), ColorLevel::TrueColor) => format!("\x1b[{extended};2;{r};{g};{b}m"),
            (Self::Rgb(r, g, b), ColorLevel::Ansi256) => {
                format!("\x1b[{extended};5;{}m", rgb_to_ansi256(r, g, b))
            }
            (Self::Rgb(r, g, b), _) => {
                format!("\x1b[{}m", ansi256_to_basic(rgb_to_ansi256(r, g, b)) + offset)
            }
            (Self::Ansi256(code), ColorLevel::Basic) => {
                format!("\x1b[{}m", ansi256_to_basic(code.into()) + offset)
            }
            (Self::Ansi256(code), _) => format!("\x1b[{extended};5;{code}m"),
            _ => return None,
        })
    }
}

impl From<&str> for Color {
    fn from(color: &str) -> Self {
        Self::parse(color)
    }
}

impl From<String> for Color {
    fn from(color: String) -> Self {
        Self::parse(&color)
    }
}

impl From<&String> for Color {
    fn from(color: &String) -> Self {
        Self::parse(color)
    }
}

impl<T: Into<Color>> From<Option<T>> for Color {
    fn from(color: Option<T>) -> Self {
        color.map_or(Self::Unset, Into::into)
    }
}

/// The first run of six or three hex digits, or black if there is none.
fn parse_hex(color: &str) -> Color {
    let bytes = color.as_bytes();
    let hex = |i: usize, len: usize| {
        bytes.get(i..i + len).filter(|digits| digits.iter().all(u8::is_ascii_hexdigit))
    };
    let digit = |b: u8| char::from(b).to_digit(16).unwrap_or(0) as u16;
    for i in 0..bytes.len() {
        if let Some(d) = hex(i, 6) {
            let channel = |n: usize| digit(d[n]) * 16 + digit(d[n + 1]);
            return Color::Rgb(channel(0), channel(2), channel(4));
        }
        if let Some(d) = hex(i, 3) {
            return Color::Rgb(digit(d[0]) * 17, digit(d[1]) * 17, digit(d[2]) * 17);
        }
    }
    Color::Rgb(0, 0, 0)
}

fn parse_number(s: &str) -> Option<u16> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().unwrap_or(u16::MAX))
}

/// `ansi256(n)`, with at most one space on each side of the number.
fn parse_ansi256(color: &str) -> Option<Color> {
    let number = color.strip_prefix("ansi256(")?.strip_suffix(')')?;
    let number = number.strip_prefix(char::is_whitespace).unwrap_or(number);
    let number = number.strip_suffix(char::is_whitespace).unwrap_or(number);
    parse_number(number).map(Color::Ansi256)
}

fn parse_rgb(color: &str) -> Option<Color> {
    let channels = color.strip_prefix("rgb(")?.strip_suffix(')')?;
    let mut channels = channels.split(',').map(|n| parse_number(n.trim()));
    match (channels.next(), channels.next(), channels.next(), channels.next()) {
        (Some(Some(r)), Some(Some(g)), Some(Some(b)), None) => Some(Color::Rgb(r, g, b)),
        _ => None,
    }
}

/// JavaScript's `Math.round`.
fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}

fn rgb_to_ansi256(r: u16, g: u16, b: u16) -> u32 {
    if r == g && g == b {
        return match r {
            0..=7 => 16,
            249.. => 231,
            _ => js_round((f64::from(r) - 8.0) / 247.0 * 24.0) as u32 + 232,
        };
    }
    let channel = |c: u16| js_round(f64::from(c) / 255.0 * 5.0) as u32;
    16 + 36 * channel(r) + 6 * channel(g) + channel(b)
}

fn ansi256_to_basic(code: u32) -> u32 {
    let (r, g, b) = match code {
        0..=7 => return 30 + code,
        8..=15 => return 90 + code - 8,
        232.. => {
            let gray = (f64::from(code - 232) * 10.0 + 8.0) / 255.0;
            (gray, gray, gray)
        }
        _ => {
            let code = code - 16;
            let remainder = code % 36;
            (f64::from(code / 36) / 5.0, f64::from(remainder / 6) / 5.0, f64::from(remainder % 6) / 5.0)
        }
    };
    let value = r.max(g).max(b) * 2.0;
    if value == 0.0 {
        return 30;
    }
    let bit = |c: f64| js_round(c) as u32;
    let code = 30 + (bit(b) << 2 | bit(g) << 1 | bit(r));
    if value == 2.0 { code + 60 } else { code }
}

/// Text modifiers that can be combined with colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modifier {
    Bold,
    Dim,
    Italic,
    Underline,
    Strikethrough,
    Inverse,
}

impl Modifier {
    fn codes(self) -> (&'static str, &'static str) {
        match self {
            Self::Bold => ("\x1b[1m", "\x1b[22m"),
            Self::Dim => ("\x1b[2m", "\x1b[22m"),
            Self::Italic => ("\x1b[3m", "\x1b[23m"),
            Self::Underline => ("\x1b[4m", "\x1b[24m"),
            Self::Inverse => ("\x1b[7m", "\x1b[27m"),
            Self::Strikethrough => ("\x1b[9m", "\x1b[29m"),
        }
    }

    pub fn apply(self, text: &str) -> Cow<'_, str> {
        if color_level() == ColorLevel::None {
            return Cow::Borrowed(text);
        }
        let (open, close) = self.codes();
        surround(text, open, close)
    }
}

/// Color `text`. An unset color leaves it unchanged.
pub fn colorize(text: &str, color: Color, layer: Layer) -> Cow<'_, str> {
    let close = if layer == Layer::Background { "\x1b[49m" } else { "\x1b[39m" };
    match color.open_code(layer, color_level()) {
        Some(open) => surround(text, &open, close),
        None => Cow::Borrowed(text),
    }
}

/// Put `text` between two codes, reopening the style after nested closing codes and closing it
/// around line breaks.
fn surround<'a>(text: &'a str, open: &str, close: &str) -> Cow<'a, str> {
    if text.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + open.len() + close.len());
    out.push_str(open);
    let bytes = text.as_bytes();
    let mut copied = 0;
    for i in 0..bytes.len() {
        match bytes[i] {
            ESC if text[i..].starts_with(close) => {
                let end = i + close.len();
                out.push_str(&text[copied..end]);
                out.push_str(open);
                copied = end;
            }
            b'\n' => {
                let end = if i > 0 && bytes[i - 1] == b'\r' { i - 1 } else { i };
                out.push_str(&text[copied.min(end)..end]);
                out.push_str(close);
                out.push_str(&text[end..=i]);
                out.push_str(open);
                copied = i + 1;
            }
            _ => {}
        }
    }
    out.push_str(&text[copied..]);
    out.push_str(close);
    Cow::Owned(out)
}
