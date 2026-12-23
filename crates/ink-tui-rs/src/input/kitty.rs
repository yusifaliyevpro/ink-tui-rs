//! Port of Ink's `kitty-keyboard`: options for the
//! [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/).

/// What the terminal is asked to report about keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KittyFlag {
    /// Makes keys distinguishable that look the same otherwise, such as Tab and Ctrl+I.
    DisambiguateEscapeCodes = 1,
    /// Report repeated and released keys too.
    ReportEventTypes = 2,
    /// Accepted, but alternate keys are not made available.
    ReportAlternateKeys = 4,
    /// Combine with [`KittyFlag::ReportAssociatedText`] to get shifted and composed text.
    ReportAllKeysAsEscapeCodes = 8,
    /// Turns on [`KittyFlag::ReportAllKeysAsEscapeCodes`] as well.
    ReportAssociatedText = 16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KittyMode {
    /// Ask the terminal whether it supports the protocol.
    #[default]
    Auto,
    Enabled,
    Disabled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KittyKeyboardOptions {
    pub mode: KittyMode,
    pub flags: Vec<KittyFlag>,
}

impl Default for KittyKeyboardOptions {
    fn default() -> Self {
        Self { mode: KittyMode::Auto, flags: vec![KittyFlag::DisambiguateEscapeCodes] }
    }
}

/// The number that stands for `flags` in the protocol.
pub fn resolve_flags(flags: &[KittyFlag]) -> u8 {
    let mut bits = flags.iter().fold(0, |bits, flag| bits | *flag as u8);
    if flags.contains(&KittyFlag::ReportAssociatedText) {
        // Text is only defined for keys that are reported as escape codes.
        bits |= KittyFlag::ReportAllKeysAsEscapeCodes as u8;
    }
    bits
}

/// Bits of the protocol's modifier parameter, which is one more than their sum.
pub mod modifiers {
    pub const SHIFT: u32 = 1;
    pub const ALT: u32 = 2;
    pub const CTRL: u32 = 4;
    pub const SUPER: u32 = 8;
    pub const HYPER: u32 = 16;
    pub const META: u32 = 32;
    pub const CAPS_LOCK: u32 = 64;
    pub const NUM_LOCK: u32 = 128;
}
