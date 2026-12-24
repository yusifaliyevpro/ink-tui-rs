//! Turning terminal input into key presses.

pub(crate) mod keypress;
pub(crate) mod kitty;
pub(crate) mod parser;

pub use keypress::KeyEventType;
pub use kitty::{KittyFlag, KittyKeyboardOptions, KittyMode, modifiers as kitty_modifiers};

use keypress::Keypress;

/// The key that was pressed, and which modifiers were held.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Key {
    /// The up arrow key.
    pub up_arrow: bool,
    /// The down arrow key.
    pub down_arrow: bool,
    /// The left arrow key.
    pub left_arrow: bool,
    /// The right arrow key.
    pub right_arrow: bool,
    /// The Page Down key.
    pub page_down: bool,
    /// The Page Up key.
    pub page_up: bool,
    /// The Home key.
    pub home: bool,
    /// The End key.
    pub end: bool,
    /// Enter. Ink calls it `return`, which is a keyword in Rust.
    pub return_: bool,
    /// The Escape key.
    pub escape: bool,
    /// Ctrl was held.
    pub ctrl: bool,
    /// Shift was held. Terminals only report it for some keys, and for uppercase letters.
    pub shift: bool,
    /// The Tab key.
    pub tab: bool,
    /// The Backspace key.
    pub backspace: bool,
    /// The Delete key.
    pub delete: bool,
    /// Alt, or Option on a Mac.
    pub meta: bool,
    /// Cmd on a Mac, or the Windows key. Needs the kitty keyboard protocol.
    pub super_: bool,
    /// Needs the kitty keyboard protocol.
    pub hyper: bool,
    /// Needs the kitty keyboard protocol.
    pub caps_lock: bool,
    /// Needs the kitty keyboard protocol.
    pub num_lock: bool,
    /// Needs the kitty keyboard protocol.
    pub event_type: Option<KeyEventType>,
}

impl Key {
    fn new(keypress: &Keypress) -> Self {
        let is = |name| keypress.name == name;
        Self {
            up_arrow: is("up"),
            down_arrow: is("down"),
            left_arrow: is("left"),
            right_arrow: is("right"),
            page_down: is("pagedown"),
            page_up: is("pageup"),
            home: is("home"),
            end: is("end"),
            return_: is("return"),
            escape: is("escape"),
            ctrl: keypress.ctrl,
            shift: keypress.shift,
            tab: is("tab"),
            backspace: is("backspace"),
            delete: is("delete"),
            meta: keypress.meta,
            super_: keypress.super_,
            hyper: keypress.hyper,
            caps_lock: keypress.caps_lock,
            num_lock: keypress.num_lock,
            event_type: keypress.event_type,
        }
    }
}

/// The text a key press types and the key itself, as `use_input` passes them on.
pub(crate) fn describe(keypress: &Keypress) -> (String, Key) {
    let mut key = Key::new(keypress);
    let is_kitty = keypress.is_kitty_protocol;
    let input: &str = if is_kitty {
        if keypress.is_printable { keypress.text.as_deref().unwrap_or(&keypress.name) } else { "" }
    } else if keypress.is_non_alphanumeric() {
        ""
    } else if keypress.ctrl {
        if keypress.name == "space" { " " } else { &keypress.name }
    } else {
        &keypress.sequence
    };
    // Left over from a sequence that never became complete.
    let input = input.strip_prefix('\x1b').unwrap_or(input);
    if !is_kitty && matches!(input.as_bytes(), [b'A'..=b'Z']) {
        key.shift = true;
    }
    (input.to_owned(), key)
}
