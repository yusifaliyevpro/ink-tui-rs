use std::rc::Rc;

use crate::app::{App, use_app};
use crate::error::Result;
use crate::terminal::{InputStream, OutputStream};

/// The app's output. Returned by [`use_stdout`].
#[derive(Clone, Copy, PartialEq)]
pub struct Stdout(App);

impl Stdout {
    /// Print text above the app. It is not wrapped or styled, and needs a line break at the end.
    pub fn write(self, data: impl AsRef<str>) {
        if let Some(ink) = self.0.ink() {
            ink.write_to_stdout(data.as_ref());
        }
    }

    /// The stream itself, or `None` without a running app. Writing to it breaks the app's display.
    pub fn stdout(self) -> Option<Rc<dyn OutputStream>> {
        self.0.ink().map(|ink| Rc::clone(&ink.stdout))
    }
}

/// Print something while the app is running.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Example() -> Element {
///     let stdout = use_stdout();
///     use_effect(move || stdout.write("Hello from Ink to stdout\n"), ());
///     jsx! { <Text>"..."</Text> }
/// }
/// ```
///
/// [`ink_tui::println!`](crate::println) does the same from anywhere.
pub fn use_stdout() -> Stdout {
    Stdout(use_app())
}

/// The app's error output. Returned by [`use_stderr`].
#[derive(Clone, Copy, PartialEq)]
pub struct Stderr(App);

impl Stderr {
    /// Like [`Stdout::write`], for the error output.
    pub fn write(self, data: impl AsRef<str>) {
        if let Some(ink) = self.0.ink() {
            ink.write_to_stderr(data.as_ref());
        }
    }

    /// The stream itself, or `None` without a running app.
    pub fn stderr(self) -> Option<Rc<dyn OutputStream>> {
        self.0.ink().map(|ink| Rc::clone(&ink.stderr))
    }
}

/// Like [`use_stdout`], for the error output.
pub fn use_stderr() -> Stderr {
    Stderr(use_app())
}

/// The app's input. Returned by [`use_stdin`].
#[derive(Clone, Copy, PartialEq)]
pub struct Stdin(App);

impl Stdin {
    /// The stream itself, or `None` without a running app.
    pub fn stdin(self) -> Option<Rc<dyn InputStream>> {
        self.0.ink().map(|ink| Rc::clone(&ink.stdin))
    }

    /// Whether the app can get key presses. False when input comes from a file or another program.
    pub fn is_raw_mode_supported(self) -> bool {
        self.0.ink().is_some_and(|ink| ink.stdin.is_raw_mode_supported())
    }

    /// Ask for raw mode, or stop needing it. Raw mode is on while anything in the app needs it, so
    /// every `true` has to be followed by a `false` at some point.
    ///
    /// # Errors
    ///
    /// When raw mode is not supported.
    pub fn set_raw_mode(self, is_enabled: bool) -> Result {
        self.0.ink().map_or(Ok(()), |ink| ink.set_raw_mode(is_enabled))
    }

    /// Have pastes marked in the input, or stop. Counts like [`set_raw_mode`](Self::set_raw_mode).
    pub fn set_bracketed_paste_mode(self, is_enabled: bool) {
        if let Some(ink) = self.0.ink() {
            ink.set_bracketed_paste_mode(is_enabled);
        }
    }
}

/// Access to the input stream. To handle key presses, use [`use_input`](crate::use_input).
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Menu() -> Element {
///     if use_stdin().is_raw_mode_supported() {
///         jsx! { <Text>"Press a key"</Text> }
///     } else {
///         jsx! { <Text>"This needs a terminal"</Text> }
///     }
/// }
/// ```
pub fn use_stdin() -> Stdin {
    Stdin(use_app())
}

/// Whether the app is rendered for a screen reader, to show something else for them.
pub fn use_is_screen_reader_enabled() -> bool {
    use_app().ink().is_some_and(|ink| ink.is_screen_reader_enabled)
}
