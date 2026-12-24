//! Printing while an app is running: the counterpart of Ink's `patchConsole`.
//!
//! The standard library's `println!` can't be redirected, so there are versions of it that know
//! about running apps.

use std::fmt;
use std::sync::Mutex;

use super::ink::{Ink, find};
use crate::event_loop::{Remote, remote};
use crate::terminal::system;

/// Where a line of output goes.
#[derive(Clone, Copy)]
pub enum Console {
    /// Standard output.
    Stdout,
    /// Standard error.
    Stderr,
}

struct Patched {
    app: u64,
    thread: std::thread::ThreadId,
    remote: Remote,
}

/// Apps that print for others, the most recent one last.
static PATCHED: Mutex<Vec<Patched>> = Mutex::new(Vec::new());

fn patched() -> std::sync::MutexGuard<'static, Vec<Patched>> {
    PATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn patch(ink: &Ink) {
    if ink.options.patch_console && !ink.options.debug {
        patched().push(Patched { app: ink.id, thread: std::thread::current().id(), remote: remote() });
    }
}

pub(super) fn restore(ink: &Ink) {
    let thread = std::thread::current().id();
    patched().retain(|patched| patched.app != ink.id || patched.thread != thread);
}

fn print_with(app: u64, console: Console, text: &str) {
    match (find(app), console) {
        (Some(ink), Console::Stdout) => ink.write_to_stdout(text),
        (Some(ink), Console::Stderr) => ink.write_to_stderr(text),
        (None, Console::Stdout) => system::print(text),
        (None, Console::Stderr) => system::eprint(text),
    }
}

/// Print above the app that is running, preferably on this thread, or like the standard library when there is none.
pub fn print(console: Console, arguments: fmt::Arguments<'_>, end: &str) {
    let text = format!("{arguments}{end}");
    let target = {
        let patched = patched();
        let own_thread = std::thread::current().id();
        let app = patched.iter().rfind(|app| app.thread == own_thread).or(patched.last());
        app.map(|app| (app.app, app.thread, app.remote.clone()))
    };
    match target {
        Some((app, thread, _)) if thread == std::thread::current().id() => print_with(app, console, &text),
        // Apps can only be reached on their own thread.
        Some((app, _, remote)) => remote.send(move || print_with(app, console, &text)),
        None => match console {
            Console::Stdout => system::print(&text),
            Console::Stderr => system::eprint(&text),
        },
    }
}

/// Like [`std::println!`], but prints above a running app instead of into it.
///
/// ```
/// use ink_tui::println;
///
/// println!("Done with {} files", 3);
/// ```
///
/// It works from every thread. Without an app it does the same as the standard library's.
#[macro_export]
macro_rules! println {
    ($($argument:tt)*) => {
        $crate::__private::print($crate::__private::Console::Stdout, ::core::format_args!($($argument)*), "\n")
    };
}

/// Like [`std::print!`], but prints above a running app instead of into it.
#[macro_export]
macro_rules! print {
    ($($argument:tt)*) => {
        $crate::__private::print($crate::__private::Console::Stdout, ::core::format_args!($($argument)*), "")
    };
}

/// Like [`std::eprintln!`], but prints above a running app instead of into it.
#[macro_export]
macro_rules! eprintln {
    ($($argument:tt)*) => {
        $crate::__private::print($crate::__private::Console::Stderr, ::core::format_args!($($argument)*), "\n")
    };
}

/// Like [`std::eprint!`], but prints above a running app instead of into it.
#[macro_export]
macro_rules! eprint {
    ($($argument:tt)*) => {
        $crate::__private::print($crate::__private::Console::Stderr, ::core::format_args!($($argument)*), "")
    };
}
