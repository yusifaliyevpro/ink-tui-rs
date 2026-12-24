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

/// When to use the kitty keyboard protocol.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KittyMode {
    /// Ask the terminal whether it supports the protocol.
    #[default]
    Auto,
    /// Always.
    Enabled,
    /// Never.
    Disabled,
}

/// How to use the kitty keyboard protocol, which reports keys that terminals normally can't tell apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KittyKeyboardOptions {
    /// When to use it.
    pub mode: KittyMode,
    /// What the terminal should report.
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
    /// Shift.
    pub const SHIFT: u32 = 1;
    /// Alt, or Option on a Mac.
    pub const ALT: u32 = 2;
    /// Ctrl.
    pub const CTRL: u32 = 4;
    /// The Windows key, or Command on a Mac.
    pub const SUPER: u32 = 8;
    /// Hyper.
    pub const HYPER: u32 = 16;
    /// Meta.
    pub const META: u32 = 32;
    /// Caps Lock is on.
    pub const CAPS_LOCK: u32 = 64;
    /// Num Lock is on.
    pub const NUM_LOCK: u32 = 128;
}
