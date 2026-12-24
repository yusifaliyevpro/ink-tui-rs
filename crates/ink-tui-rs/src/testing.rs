//! Tools for testing components without a terminal, like the `ink-testing-library` package.
//!
//! ```
//! use ink_tui::prelude::*;
//! use ink_tui::testing;
//!
//! #[component]
//! fn Counter() -> Element {
//!     let (count, set_count) = use_state(|| 0);
//!     use_input(move |_, key| {
//!         if key.up_arrow {
//!             set_count.update(|count| count + 1);
//!         }
//!     });
//!     jsx! { <Text>"Count: " {count}</Text> }
//! }
//!
//! let app = testing::render(jsx! { <Counter /> });
//! assert_eq!(app.last_frame(), "Count: 0");
//! app.stdin.write("\x1b[A");
//! assert_eq!(app.last_frame(), "Count: 1");
//! ```
//!
//! Time stands still in tests, so timers and animations only run with [`advance`], or while waiting
//! for something, as with [`Instance::wait_until_exit`]. Nothing really waits, so tests are fast.

use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;
use std::time::Duration;

use crate::app::{Instance, RenderOptions};
use crate::event_loop::{clock, queue_microtask, run_ready};
use crate::runtime::IntoElement;
use crate::terminal::{InputListener, InputStream, OutputStream};
use crate::text::color::ColorLevel;

/// An output that remembers everything written to it.
pub struct TestStdout {
    writes: RefCell<Vec<String>>,
    columns: Cell<Option<usize>>,
    rows: Cell<Option<usize>>,
    is_tty: Cell<bool>,
    is_writable: Cell<bool>,
    resize_listener: RefCell<Option<Rc<dyn Fn()>>>,
}

impl TestStdout {
    /// A terminal with the given number of columns, and 24 rows.
    pub fn new(columns: usize) -> Rc<Self> {
        Rc::new(Self {
            writes: RefCell::default(),
            columns: Cell::new(Some(columns)),
            rows: Cell::new(Some(24)),
            is_tty: Cell::new(true),
            is_writable: Cell::new(true),
            resize_listener: RefCell::default(),
        })
    }

    /// An output that isn't a terminal, like a file.
    pub fn piped(columns: usize) -> Rc<Self> {
        let stdout = Self::new(columns);
        stdout.is_tty.set(false);
        stdout
    }

    /// Change the size and tell the app about it.
    pub fn resize(&self, columns: usize, rows: usize) {
        self.set_size(Some(columns), Some(rows));
        self.emit_resize();
    }

    /// Change the size without telling the app.
    pub fn set_size(&self, columns: Option<usize>, rows: Option<usize>) {
        self.columns.set(columns);
        self.rows.set(rows);
    }

    /// Tell the app that the size changed.
    pub fn emit_resize(&self) {
        let listener = self.resize_listener.borrow().clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    /// Whether the app wants to know about changes of the size.
    pub fn has_resize_listener(&self) -> bool {
        self.resize_listener.borrow().is_some()
    }

    /// Behave as if the other side was gone.
    pub fn close(&self) {
        self.is_writable.set(false);
    }

    /// Everything that was written, one entry per write.
    pub fn writes(&self) -> Vec<String> {
        self.writes.borrow().clone()
    }

    /// The last thing written that isn't empty.
    pub fn last_write(&self) -> String {
        self.writes.borrow().iter().rfind(|write| !write.is_empty()).cloned().unwrap_or_default()
    }

    /// Everything that was written, in one string.
    pub fn output(&self) -> String {
        self.writes.borrow().concat()
    }

    /// Forget everything that was written.
    pub fn clear(&self) {
        self.writes.borrow_mut().clear();
    }
}

impl OutputStream for TestStdout {
    fn write(&self, data: &str) -> io::Result<()> {
        self.writes.borrow_mut().push(data.to_owned());
        Ok(())
    }

    fn is_tty(&self) -> bool {
        self.is_tty.get()
    }

    fn columns(&self) -> Option<usize> {
        self.columns.get()
    }

    fn rows(&self) -> Option<usize> {
        self.rows.get()
    }

    fn is_writable(&self) -> bool {
        self.is_writable.get()
    }

    fn set_resize_listener(&self, listener: Option<Rc<dyn Fn()>>) {
        *self.resize_listener.borrow_mut() = listener;
    }
}

/// An input to type into.
pub struct TestStdin {
    listener: RefCell<Option<InputListener>>,
    is_tty: Cell<bool>,
    raw_mode_changes: RefCell<Vec<bool>>,
    /// Typed before anything listened.
    buffer: RefCell<String>,
    fails: Cell<bool>,
    listener_changes: Cell<usize>,
}

impl TestStdin {
    /// A terminal without any input yet.
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            listener: RefCell::default(),
            is_tty: Cell::new(true),
            raw_mode_changes: RefCell::default(),
            buffer: RefCell::default(),
            fails: Cell::default(),
            listener_changes: Cell::default(),
        })
    }

    /// An input that isn't a terminal, like a file. Hooks such as `use_input` don't work with it.
    pub fn piped() -> Rc<Self> {
        let stdin = Self::new();
        stdin.is_tty.set(false);
        stdin
    }

    /// Type something, and let the app react to it.
    pub fn write(&self, data: &str) {
        // Hooks start to listen in an effect, which has to run before.
        run_ready();
        self.send(data);
        run_ready();
    }

    /// Type something without letting the app do anything else before or after.
    pub fn send(&self, data: &str) {
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener(data);
        }
    }

    /// Type something before the app is ready for it. Terminals keep it until then.
    pub fn type_ahead(&self, data: &str) {
        self.buffer.borrow_mut().push_str(data);
    }

    /// Make turning raw mode off fail.
    pub fn set_fails(&self, fails: bool) {
        self.fails.set(fails);
    }

    /// Whether the app reads input.
    pub fn is_listening(&self) -> bool {
        self.listener.borrow().is_some()
    }

    /// How often the app started or stopped to listen.
    pub fn listener_changes(&self) -> usize {
        self.listener_changes.get()
    }

    /// Whether the app turned raw mode on.
    pub fn is_raw(&self) -> bool {
        self.raw_mode_changes.borrow().last().copied().unwrap_or(false)
    }

    /// Every change of raw mode so far.
    pub fn raw_mode_changes(&self) -> Vec<bool> {
        self.raw_mode_changes.borrow().clone()
    }
}

impl InputStream for TestStdin {
    fn is_tty(&self) -> bool {
        self.is_tty.get()
    }

    fn set_raw_mode(&self, is_enabled: bool) -> io::Result<()> {
        if self.fails.get() && !is_enabled {
            return Err(io::Error::other("the terminal is gone"));
        }
        self.raw_mode_changes.borrow_mut().push(is_enabled);
        Ok(())
    }

    fn set_listener(&self, listener: Option<InputListener>) {
        if let Some(listener) = listener.clone() {
            let buffered = self.buffer.take();
            if !buffered.is_empty() {
                queue_microtask(move || listener(&buffered));
            }
        }
        self.listener_changes.set(self.listener_changes.get() + 1);
        *self.listener.borrow_mut() = listener;
    }
}

/// An app that runs in a test. Returned by [`render`].
pub struct TestInstance {
    /// What the app writes to standard output.
    pub stdout: Rc<TestStdout>,
    /// What the app writes to standard error.
    pub stderr: Rc<TestStdout>,
    /// Types into the app.
    pub stdin: Rc<TestStdin>,
    instance: Instance,
}

impl std::ops::Deref for TestInstance {
    type Target = Instance;

    fn deref(&self) -> &Instance {
        &self.instance
    }
}

impl TestInstance {
    /// What the app shows, or showed last. In debug mode, as with [`render`], that includes everything
    /// `<Static>` printed.
    pub fn last_frame(&self) -> String {
        run_ready();
        self.instance.last_frame()
    }

    /// Everything the app has shown so far.
    pub fn frames(&self) -> Vec<String> {
        run_ready();
        self.stdout.writes()
    }
}

/// Start an app with 100 columns that writes every frame in full.
///
/// This freezes the clock of the current thread. Time only passes with [`advance`].
pub fn render(element: impl IntoElement) -> TestInstance {
    let options = RenderOptions {
        debug: true,
        exit_on_ctrl_c: false,
        patch_console: false,
        ..RenderOptions::default()
    };
    render_with(element, options)
}

/// Like [`render`], with options. The streams in them are ignored.
pub fn render_with(element: impl IntoElement, options: RenderOptions) -> TestInstance {
    render_to(TestStdout::new(100), TestStdin::new(), element, options)
}

/// Like [`render_with`], with an output of another size or kind.
pub fn render_to(
    stdout: Rc<TestStdout>,
    stdin: Rc<TestStdin>,
    element: impl IntoElement,
    options: RenderOptions,
) -> TestInstance {
    clock::freeze();
    let stderr = TestStdout::new(100);
    let options = RenderOptions {
        stdout: Some(Rc::<TestStdout>::clone(&stdout)),
        stderr: Some(Rc::<TestStdout>::clone(&stderr)),
        stdin: Some(Rc::<TestStdin>::clone(&stdin)),
        // Tests give the same results in CI.
        interactive: options.interactive.or(Some(stdout.is_tty())),
        ..options
    };
    let instance = crate::app::render_with(element, options);
    TestInstance { stdout, stderr, stdin, instance }
}

/// Let time pass. Timers on the way run at exactly the right moment, without waiting.
pub fn advance(duration: Duration) {
    clock::advance(duration);
}

/// How many timers are waiting on this thread.
pub fn timer_count() -> usize {
    clock::timer_count()
}

/// Handle everything that is ready, such as effects and state updates.
pub fn settle() {
    run_ready();
}

/// Behave as on Windows, or as everywhere else. Windows needs another way to update full screens.
///
/// Applies to apps that are started later on the same thread.
pub fn set_is_windows(is_windows: bool) {
    crate::app::set_is_windows(is_windows);
}

/// Use a color level for the current thread only. Tests run in parallel, and
/// [`set_color_level`](crate::set_color_level) would affect all of them.
pub fn set_color_level(level: ColorLevel) {
    crate::text::color::set_thread_color_level(level);
}
