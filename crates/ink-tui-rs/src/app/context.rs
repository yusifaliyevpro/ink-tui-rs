//! What hooks get to know about the app around them.

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::ink::{self, Ink};
use crate::dom::Dom;
use crate::error::{Error, Result};
use crate::event_loop::{is_ending, next_turn};
use crate::runtime::{Context, create_context, use_context};

/// The tree that a component is rendered into.
#[derive(Clone)]
pub(crate) struct RootNode(Weak<RefCell<Dom>>);

impl RootNode {
    pub fn new(dom: &Rc<RefCell<Dom>>) -> Self {
        Self(Rc::downgrade(dom))
    }

    pub fn dom(&self) -> Option<Rc<RefCell<Dom>>> {
        self.0.upgrade()
    }
}

impl PartialEq for RootNode {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.0, &other.0)
    }
}

pub(crate) static ROOT: Context<Option<RootNode>> = create_context(|| None);

pub(crate) static APP: Context<App> = create_context(|| App(None));

/// The app a component belongs to. Returned by [`use_app`].
///
/// It is `Copy`, so it can be used in any number of closures. Without a terminal, as in
/// [`render_to_string`](crate::render_to_string), and after the app has ended, it does nothing.
#[derive(Clone, Copy, PartialEq)]
pub struct App(Option<u64>);

impl App {
    pub(super) fn new(id: u64) -> Self {
        Self(Some(id))
    }

    pub(crate) fn ink(self) -> Option<Rc<Ink>> {
        self.0.and_then(ink::find)
    }

    /// End the app. [`wait_until_exit`](crate::Instance::wait_until_exit) returns `Ok(())`.
    pub fn exit(self) {
        if let Some(ink) = self.ink() {
            ink.exit(Ok(None));
        }
    }

    /// End the app with a result for [`wait_for_result`](crate::Instance::wait_for_result).
    pub fn exit_with(self, value: impl Any) {
        if let Some(ink) = self.ink() {
            ink.exit(Ok(Some(Rc::new(value))));
        }
    }

    /// End the app with an error for [`wait_until_exit`](crate::Instance::wait_until_exit).
    #[track_caller]
    pub fn exit_with_error(self, error: impl Into<Error>) {
        let error = error.into();
        if let Some(ink) = self.ink() {
            ink.exit(Err(error));
        }
    }

    /// Wait until all updates so far are on screen.
    ///
    /// ```
    /// use ink_tui::prelude::*;
    ///
    /// #[component]
    /// fn Example() -> Element {
    ///     let app = use_app();
    ///     use_effect(
    ///         move || {
    ///             spawn(async move {
    ///                 app.wait_until_render_flush().await;
    ///                 // "Hello" is visible now.
    ///             })
    ///         },
    ///         (),
    ///     );
    ///     jsx! { <Text>"Hello"</Text> }
    /// }
    /// ```
    pub async fn wait_until_render_flush(self) {
        match self.ink() {
            Some(ink) => ink.wait_until_render_flush().await,
            None => next_turn().await,
        }
    }

    /// Hand the terminal over to another program, such as an editor, while `run` runs.
    ///
    /// Afterwards the app is drawn again, even when `run` panics.
    ///
    /// ```no_run
    /// # use ink_tui::prelude::*;
    /// # use std::process::Command;
    /// # fn edit(app: App) -> Result {
    /// let status = app.suspend_terminal(|| Command::new("vim").arg("notes.txt").status())??;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// The app stands still in the meantime. Use [`suspend`](Self::suspend) to keep it running.
    ///
    /// # Errors
    ///
    /// When the terminal is already suspended.
    pub fn suspend_terminal<R>(self, run: impl FnOnce() -> R) -> Result<R> {
        let _suspension = self.suspend()?;
        Ok(run())
    }

    /// Hand the terminal over to another program until the returned value is dropped or resumed.
    ///
    /// ```no_run
    /// # use ink_tui::prelude::*;
    /// # use std::process::Command;
    /// # async fn edit(app: App) -> Result {
    /// let suspension = app.suspend()?;
    /// spawn_blocking(|| Command::new("vim").status()).await?;
    /// suspension.resume();
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// When the terminal is already suspended.
    pub fn suspend(self) -> Result<TerminalSuspension> {
        let ink = self.ink();
        if let Some(ink) = &ink {
            ink.begin_suspend()?;
        }
        Ok(TerminalSuspension(ink))
    }
}

/// The app doesn't use the terminal as long as this exists. Returned by [`App::suspend`].
#[must_use = "the app takes the terminal back as soon as this is dropped"]
pub struct TerminalSuspension(Option<Rc<Ink>>);

impl TerminalSuspension {
    /// Give the terminal back to the app. Dropping has the same effect.
    pub fn resume(self) {
        drop(self);
    }
}

impl Drop for TerminalSuspension {
    fn drop(&mut self) {
        if let Some(ink) = self.0.take().filter(|_| !is_ending()) {
            ink.end_suspend();
        }
    }
}

/// Access to the app, for example to end it.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Quit() -> Element {
///     let app = use_app();
///     use_input(move |input, _| {
///         if input == "q" {
///             app.exit();
///         }
///     });
///     jsx! { <Text>"Press q to quit"</Text> }
/// }
/// ```
pub fn use_app() -> App {
    use_context(&APP)
}
