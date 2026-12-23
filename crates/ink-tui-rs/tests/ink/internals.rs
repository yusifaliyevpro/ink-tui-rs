//! Internal functions that Ink's tests call directly.

use std::rc::Rc;

pub use ink_tui::__private::internals::*;
pub use ink_tui::Color;
pub use ink_tui::CursorPosition;
pub use ink_tui::KeyEventType;
pub use ink_tui::style::TextWrap;
use ink_tui::testing::TestStdout;
pub use ink_tui::text::color::{Layer, colorize};
pub use ink_tui::text::sanitize::sanitize_ansi;
pub use ink_tui::text::tokenizer::{AnsiToken, tokenize_ansi};
pub use ink_tui::text::wrap_text::{TextSize, measure_text, wrap_text};

pub fn key(sequence: &str) -> InputEvent {
    InputEvent::Key(sequence.to_owned())
}

pub fn paste(text: &str) -> InputEvent {
    InputEvent::Paste(text.to_owned())
}

/// Ink has a function for this. Here it is just a comparison.
pub fn has_moved(a: Option<CursorPosition>, b: Option<CursorPosition>) -> bool {
    a != b
}

/// `LogUpdate` together with the output it writes to.
pub struct Log {
    update: LogUpdate,
    stdout: Rc<TestStdout>,
}

impl std::ops::Deref for Log {
    type Target = LogUpdate;

    fn deref(&self) -> &LogUpdate {
        &self.update
    }
}

impl Log {
    pub fn new(
        columns: impl Into<Option<usize>>,
        is_tty: bool,
        is_incremental: bool,
        shows_cursor: bool,
    ) -> Self {
        let stdout = if is_tty { TestStdout::new(80) } else { TestStdout::piped(80) };
        stdout.set_size(columns.into(), None);
        let options = LogUpdateOptions { is_incremental, shows_cursor };
        Self { update: LogUpdate::new(Rc::<TestStdout>::clone(&stdout), options), stdout }
    }

    pub fn set_columns(&self, columns: impl Into<Option<usize>>) {
        self.stdout.set_size(columns.into(), None);
    }

    /// Compare what was written since the last call.
    #[track_caller]
    pub fn expect<const N: usize>(&self, writes: [&str; N]) {
        let mut actual = self.stdout.writes();
        actual.retain(|write| !write.is_empty());
        self.stdout.clear();
        assert_eq!(actual, writes);
    }
}
