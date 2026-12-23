use std::rc::{Rc, Weak};

use super::RenderOptions;
use super::ink::{ExitResult, Ink, find_by_stream, unmount_all};
use crate::error::Result;
use crate::event_loop::{is_ending, run_until, spawn};
use crate::runtime::{IntoElement, panics};
use crate::terminal::{InputStream, OutputStream, system};

/// A running app. Returned by [`render`].
///
/// The app ends when this is dropped, so keep it for as long as the app should run.
#[must_use = "the app ends right away unless you call `wait_until_exit()`"]
#[derive(Clone)]
pub struct Instance(Rc<Guard>);

/// Ends the app together with its last [`Instance`].
struct Guard(Rc<Ink>);

impl Drop for Guard {
    fn drop(&mut self) {
        if !is_ending() {
            self.0.unmount();
        }
    }
}

thread_local! {
    static GUARDS: std::cell::RefCell<Vec<Weak<Guard>>> = std::cell::RefCell::default();
}

/// Show an element in the terminal.
///
/// ```no_run
/// use ink_tui::prelude::*;
///
/// fn main() -> Result {
///     render(jsx! { <Text color="green">"Hello"</Text> }).wait_until_exit()
/// }
/// ```
pub fn render(element: impl IntoElement) -> Instance {
    render_with(element, RenderOptions::default())
}

/// Like [`render`], with options.
///
/// ```no_run
/// use ink_tui::prelude::*;
///
/// # fn main() -> Result {
/// let options = RenderOptions { alternate_screen: true, ..RenderOptions::default() };
/// render_with(jsx! { <Text>"Hello"</Text> }, options).wait_until_exit()
/// # }
/// ```
pub fn render_with(element: impl IntoElement, options: RenderOptions) -> Instance {
    let stdout: Rc<dyn OutputStream> = options.stdout.clone().unwrap_or_else(system::stdout);
    let guard = match find_guard(&stdout) {
        Some(guard) => {
            system::eprint(
                "Warning: render() was called again for the same stdout before the previous Ink instance was \
                 unmounted. Reusing stdout across multiple render() calls is unsupported. Call unmount() first.\n",
            );
            guard
        }
        None => {
            let stdin: Rc<dyn InputStream> = options.stdin.clone().unwrap_or_else(system::stdin);
            let stderr: Rc<dyn OutputStream> = options.stderr.clone().unwrap_or_else(system::stderr);
            let guard = Rc::new(Guard(Ink::new(options, stdin, stdout, stderr)));
            GUARDS.with_borrow_mut(|guards| {
                guards.retain(|guard| guard.strong_count() > 0);
                guards.push(Rc::downgrade(&guard));
            });
            guard
        }
    };
    guard.0.render(element.into_element());
    Instance(guard)
}

/// There is only one app per output, because two would draw over each other.
fn find_guard(stdout: &Rc<dyn OutputStream>) -> Option<Rc<Guard>> {
    let ink = find_by_stream(stdout)?;
    GUARDS.with_borrow(|guards| {
        guards.iter().filter_map(Weak::upgrade).find(|guard| Rc::ptr_eq(&guard.0, &ink))
    })
}

impl Instance {
    /// Replace the element that is shown.
    pub fn rerender(&self, element: impl IntoElement) {
        self.0.0.render(element.into_element());
    }

    /// The live part of the last frame, except in debug mode, where everything is written every time.
    pub(crate) fn last_frame(&self) -> Option<String> {
        self.0.0.last_frame()
    }

    /// End the app from outside.
    pub fn unmount(&self) {
        self.0.0.unmount();
    }

    /// The same as [`unmount`](Self::unmount), as in Ink.
    pub fn cleanup(&self) {
        self.unmount();
    }

    /// Erase what is on screen. The next update draws everything again.
    pub fn clear(&self) {
        self.0.0.clear();
    }

    /// Run the app until it ends.
    ///
    /// Timers, input and other events are only handled in here, so an app does nothing before this
    /// is called. It also ends once nothing is left that could still happen: no timers, no spawned
    /// futures and no hooks that wait for input.
    ///
    /// # Errors
    ///
    /// Returns the error given to [`App::exit_with_error`](crate::App::exit_with_error), or the one
    /// of a component that failed.
    pub fn wait_until_exit(&self) -> Result {
        self.wait().map(drop)
    }

    /// Like [`wait_until_exit`](Self::wait_until_exit), and returns the value given to
    /// [`App::exit_with`](crate::App::exit_with) if it has type `T`.
    ///
    /// # Errors
    ///
    /// The same as for [`wait_until_exit`](Self::wait_until_exit).
    pub fn wait_for_result<T: Clone + 'static>(&self) -> Result<Option<T>> {
        Ok(self.wait()?.and_then(|value| value.downcast_ref::<T>().cloned()))
    }

    fn wait(&self) -> ExitResult {
        let ink = &self.0.0;
        restoring_terminal(|| {
            if !run_until(|| ink.exited.is_open()) {
                ink.unmount();
                run_until(|| ink.exited.is_open());
            }
        });
        ink.exit_result()
    }

    /// Run the app until all updates so far are on screen.
    pub fn wait_until_render_flush(&self) {
        let done = Rc::new(std::cell::Cell::new(false));
        let (ink, is_done) = (Rc::clone(&self.0.0), Rc::clone(&done));
        spawn(async move {
            ink.wait_until_render_flush().await;
            is_done.set(true);
        });
        restoring_terminal(|| {
            run_until(|| done.get());
        });
    }
}

/// Run the event loop. If a timer, an input handler or a future panics, the terminal is restored
/// before the message is printed, or it would be lost.
fn restoring_terminal(run: impl FnOnce()) {
    let Err(panic) = panics::catch(run) else { return };
    unmount_all();
    let message = panic
        .payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| panic.payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "Box<dyn Any>".to_owned());
    let place = panic.origin.map(|o| format!(" at {}:{}:{}", o.file, o.line, o.column)).unwrap_or_default();
    let thread = std::thread::current();
    let thread = thread.name().unwrap_or("<unnamed>").to_owned();
    let backtrace =
        panic.backtrace.map(|backtrace| format!("stack backtrace:\n{backtrace}\n")).unwrap_or_default();
    system::eprint(&format!("\nthread '{thread}' panicked{place}:\n{message}\n{backtrace}"));
    std::panic::resume_unwind(panic.payload);
}

/// End the process, after ending the apps of this thread so that the terminal is left in order.
///
/// Use it in place of [`std::process::exit`], which leaves the cursor hidden and raw mode on.
pub fn exit_process(code: i32) -> ! {
    unmount_all();
    std::process::exit(code)
}
