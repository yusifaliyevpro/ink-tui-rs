//! The terminal this process runs in.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::cell::{Cell, RefCell};
use std::io::{self, IsTerminal, Write};
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::sync::{Mutex, Once, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

use super::escapes::{
    DISABLE_PASTE, ENABLE_PASTE, ENTER_ALTERNATE_SCREEN, EXIT_ALTERNATE_SCREEN, HIDE_CURSOR, SHOW_CURSOR,
};
use super::{InputListener, InputStream, OutputStream};
use crate::event_loop::{Remote, Task, remote, spawn_task};

/// How long an app gets to clean up after a signal, before the process ends anyway.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(1);

thread_local! {
    static STDOUT: Rc<Output> = Rc::new(Output::new(Target::Stdout));
    static STDERR: Rc<Output> = Rc::new(Output::new(Target::Stderr));
    static STDIN: Rc<Input> = Rc::default();
}

pub fn stdout() -> Rc<dyn OutputStream> {
    STDOUT.with(Rc::clone)
}

pub fn stderr() -> Rc<dyn OutputStream> {
    STDERR.with(Rc::clone)
}

pub fn stdin() -> Rc<dyn InputStream> {
    STDIN.with(Rc::clone)
}

pub fn print(text: &str) {
    Target::Stdout.write(text).unwrap_or_default();
}

pub fn eprint(text: &str) {
    Target::Stderr.write(text).unwrap_or_default();
}

/// Size of the terminal, even when the output goes somewhere else.
pub fn size() -> Option<(usize, usize)> {
    let from_env = || {
        let read = |name| std::env::var(name).ok()?.parse().ok().filter(|size| *size > 0);
        Some((read("COLUMNS")?, read("LINES")?))
    };
    platform::output_size(Target::Stdout)
        .or_else(|| platform::output_size(Target::Stderr))
        .or_else(from_env)
        .or_else(platform::terminal_size)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Stdout,
    Stderr,
}

impl Target {
    fn write(self, text: &str) -> io::Result<()> {
        match self {
            Self::Stdout => {
                let mut stdout = io::stdout().lock();
                stdout.write_all(text.as_bytes())?;
                stdout.flush()
            }
            Self::Stderr => io::stderr().lock().write_all(text.as_bytes()),
        }
    }

    fn is_terminal(self) -> bool {
        match self {
            Self::Stdout => io::stdout().is_terminal(),
            Self::Stderr => io::stderr().is_terminal(),
        }
    }
}

/// The modes that this process has put the terminal into.
static MODES: Mutex<Modes> = Mutex::new(Modes::NONE);

struct Modes {
    raw: Option<platform::RawMode>,
    kitty: bool,
    paste: bool,
    alternate_screen: bool,
    hidden_cursor: bool,
}

impl Modes {
    const NONE: Self =
        Self { raw: None, kitty: false, paste: false, alternate_screen: false, hidden_cursor: false };

    /// Sequences that change modes are always written on their own.
    fn track(data: &str) {
        let change: fn(&mut Self) = match data {
            HIDE_CURSOR => |modes| modes.hidden_cursor = true,
            SHOW_CURSOR => |modes| modes.hidden_cursor = false,
            ENTER_ALTERNATE_SCREEN => |modes| modes.alternate_screen = true,
            EXIT_ALTERNATE_SCREEN => |modes| modes.alternate_screen = false,
            ENABLE_PASTE => |modes| modes.paste = true,
            DISABLE_PASTE => |modes| modes.paste = false,
            _ if data.starts_with("\x1b[>") && data.ends_with('u') => |modes| modes.kitty = true,
            _ if data.starts_with("\x1b[<") && data.ends_with('u') => |modes| modes.kitty = false,
            _ => return,
        };
        change(&mut MODES.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

/// Put the terminal back in order when the process is about to abort, and no app can do it anymore.
pub fn restore() {
    // Whoever holds the lock will not get to release it.
    let Ok(mut modes) = MODES.try_lock() else { return };
    let modes = std::mem::replace(&mut *modes, Modes::NONE);
    for (is_on, sequence) in [
        (modes.kitty, "\x1b[<u"),
        (modes.paste, DISABLE_PASTE),
        (modes.alternate_screen, EXIT_ALTERNATE_SCREEN),
        (modes.hidden_cursor, SHOW_CURSOR),
    ] {
        if is_on {
            print(sequence);
        }
    }
    if let Some(raw_mode) = modes.raw {
        let _ = raw_mode.disable();
    }
}

/// Collects what is written until it is flushed, so that a frame reaches the terminal at once.
struct Output {
    target: Target,
    is_tty: bool,
    buffer: RefCell<String>,
    is_broken: Cell<bool>,
    resize_listener: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Output {
    fn new(target: Target) -> Self {
        let is_tty = target.is_terminal() && platform::prepare_output(target);
        Self {
            target,
            is_tty,
            buffer: RefCell::default(),
            is_broken: Cell::default(),
            resize_listener: RefCell::default(),
        }
    }
}

impl OutputStream for Output {
    fn write(&self, data: &str) -> io::Result<()> {
        if self.is_tty {
            Modes::track(data);
        }
        self.buffer.borrow_mut().push_str(data);
        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        let data = self.buffer.take();
        if data.is_empty() || self.is_broken.get() {
            return Ok(());
        }
        let result = self.target.write(&data);
        self.is_broken.set(result.is_err());
        result
    }

    fn is_tty(&self) -> bool {
        self.is_tty
    }

    fn columns(&self) -> Option<usize> {
        self.is_tty.then(|| platform::output_size(self.target)).flatten().map(|(columns, _)| columns)
    }

    fn rows(&self) -> Option<usize> {
        self.is_tty.then(|| platform::output_size(self.target)).flatten().map(|(_, rows)| rows)
    }

    fn is_writable(&self) -> bool {
        !self.is_broken.get()
    }

    fn set_resize_listener(&self, listener: Option<Rc<dyn Fn()>>) {
        if listener.is_some() {
            watch_process();
        }
        *self.resize_listener.borrow_mut() = listener;
    }
}

#[derive(Default)]
struct Input {
    raw_mode: RefCell<Option<platform::RawMode>>,
    /// Reads input as long as there is a listener.
    reader: RefCell<Option<Task>>,
}

impl InputStream for Input {
    fn is_tty(&self) -> bool {
        io::stdin().is_terminal() && platform::is_input_supported()
    }

    fn set_raw_mode(&self, is_enabled: bool) -> io::Result<()> {
        let mut raw_mode = self.raw_mode.borrow_mut();
        if !is_enabled {
            MODES.lock().unwrap_or_else(PoisonError::into_inner).raw = None;
            return raw_mode.take().map_or(Ok(()), platform::RawMode::disable);
        }
        if raw_mode.is_none() {
            let enabled = platform::RawMode::enable()?;
            MODES.lock().unwrap_or_else(PoisonError::into_inner).raw = Some(enabled.clone());
            *raw_mode = Some(enabled);
        }
        Ok(())
    }

    fn set_listener(&self, listener: Option<InputListener>) {
        // Everything runs on this thread, so nothing is read after the task is cancelled.
        let reader = listener.map(|listener| {
            spawn_task(async move {
                let mut decoder = Utf8Decoder::default();
                let read = |bytes: &[u8]| {
                    let text = decoder.push(bytes);
                    if !text.is_empty() {
                        listener(&text);
                    }
                };
                // Without input the app goes on, just like after the end of a piped stdin.
                let _ = platform::read_input(read).await;
            })
        });
        if let Some(previous) = self.reader.replace(reader) {
            previous.cancel();
        }
    }
}

/// Keeps characters that arrive in pieces until they are complete.
#[derive(Default)]
struct Utf8Decoder {
    pending: Vec<u8>,
}

impl Utf8Decoder {
    fn push(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut text = String::new();
        loop {
            match std::str::from_utf8(&self.pending) {
                Ok(valid) => {
                    text.push_str(valid);
                    self.pending.clear();
                    return text;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    text.push_str(&String::from_utf8_lossy(&self.pending[..valid]));
                    let Some(invalid) = error.error_len() else {
                        self.pending.drain(..valid);
                        return text;
                    };
                    text.push(char::REPLACEMENT_CHARACTER);
                    self.pending.drain(..valid + invalid);
                }
            }
        }
    }
}

// ── Signals ──────────────────────────────────────────────────────────

/// Threads with apps that use this terminal.
static WATCHERS: Mutex<Vec<(ThreadId, Remote)>> = Mutex::new(Vec::new());

fn watchers() -> Vec<Remote> {
    let watchers = WATCHERS.lock().unwrap_or_else(PoisonError::into_inner);
    watchers.iter().map(|(_, remote)| remote.clone()).collect()
}

/// Tell this thread's app about new window sizes, and end it when the process is asked to stop.
fn watch_process() {
    static START: Once = Once::new();
    let thread = std::thread::current().id();
    let mut watchers = WATCHERS.lock().unwrap_or_else(PoisonError::into_inner);
    if !watchers.iter().any(|(other, _)| *other == thread) {
        watchers.push((thread, remote()));
    }
    drop(watchers);
    START.call_once(platform::watch);
}

fn on_resize() {
    for remote in watchers() {
        remote.send(|| {
            let listener = STDOUT.with(|stdout| stdout.resize_listener.borrow().clone());
            if let Some(listener) = listener {
                listener();
            }
        });
    }
}

/// Let every app restore the terminal before the process ends.
fn before_exit() {
    let (sender, receiver) = channel();
    let watchers = watchers();
    for remote in &watchers {
        let sender = sender.clone();
        remote.send(move || {
            crate::app::ink::unmount_all();
            let _ = sender.send(());
        });
    }
    for _ in watchers {
        // The thread may be busy, or not even run its event loop.
        if receiver.recv_timeout(CLEANUP_TIMEOUT).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Utf8Decoder;

    #[test]
    fn characters_can_arrive_in_pieces() {
        let mut decoder = Utf8Decoder::default();
        let [a, b, c, d] = "🍔".as_bytes() else { unreachable!() };
        assert_eq!(decoder.push(&[b'x', *a, *b]), "x");
        assert_eq!(decoder.push(&[*c]), "");
        assert_eq!(decoder.push(&[*d, b'y']), "🍔y");
        assert_eq!(decoder.push(&[0xff, b'z']), "\u{fffd}z");
    }
}
