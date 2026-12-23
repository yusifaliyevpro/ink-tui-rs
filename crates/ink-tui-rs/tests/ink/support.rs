//! Counterparts of Ink's test helpers.

use std::cell::Cell;
use std::rc::Rc;
pub use std::time::Duration;

use ink_tui::event_loop::clock;
pub use ink_tui::prelude::*;
pub use ink_tui::testing::{
    self, TestInstance, TestStdin, TestStdout, advance, set_color_level, settle, timer_count,
};
pub use ink_tui::{ColorLevel, OutputStream};

/// A string whose value `jsx!` doesn't check, for tests with invalid values.
pub fn unchecked(value: &str) -> &str {
    std::hint::black_box(value)
}

fn render_app(columns: usize, element: impl IntoElement, options: RenderOptions) -> String {
    clock::freeze();
    let stdout = TestStdout::new(columns);
    let options = RenderOptions {
        stdout: Some(Rc::<TestStdout>::clone(&stdout)),
        stdin: Some(TestStdin::new()),
        debug: true,
        ..options
    };
    let is_concurrent = options.concurrent;
    let _app = render_with(element, options);
    if is_concurrent {
        settle();
    }
    stdout.last_write()
}

/// Render with a live app in debug mode, like the `renderToString` helper of Ink's tests.
pub fn render_debug(columns: usize, element: impl IntoElement) -> String {
    set_default_color_level();
    render_app(columns, element, RenderOptions::default())
}

pub fn render_debug_for_screen_reader(columns: usize, element: impl IntoElement) -> String {
    set_default_color_level();
    let options = RenderOptions { is_screen_reader_enabled: Some(true), ..RenderOptions::default() };
    render_app(columns, element, options)
}

pub fn render_concurrent(columns: usize, element: impl IntoElement) -> String {
    set_default_color_level();
    render_app(columns, element, RenderOptions { concurrent: true, ..RenderOptions::default() })
}

/// Ink's `renderToString`, which works without an app.
pub fn render_plain(element: impl IntoElement, columns: usize) -> Result<String> {
    set_default_color_level();
    render_to_string(element, columns)
}

thread_local! {
    static HAS_COLOR_LEVEL: Cell<bool> = const { Cell::new(false) };
    static HAS_PLATFORM: Cell<bool> = const { Cell::new(false) };
}

/// Tests give the same results everywhere. The ones about Windows say so.
fn set_default_platform() {
    if !HAS_PLATFORM.replace(true) {
        testing::set_is_windows(false);
    }
}

pub fn use_windows() {
    HAS_PLATFORM.set(true);
    testing::set_is_windows(true);
}

/// Tests run with all colors unless they chose something else.
fn set_default_color_level() {
    if !HAS_COLOR_LEVEL.replace(true) {
        set_color_level(ColorLevel::TrueColor);
    }
}

/// A live app whose writes are compared one by one.
pub struct Session {
    pub stdout: Rc<TestStdout>,
    options: RenderOptions,
    app: std::cell::RefCell<Option<Instance>>,
}

impl Session {
    pub fn new(
        columns: impl Into<Option<usize>>,
        rows: impl Into<Option<usize>>,
        is_tty: bool,
        options: RenderOptions,
    ) -> Self {
        clock::freeze();
        set_default_color_level();
        set_default_platform();
        let stdout = if is_tty { TestStdout::new(100) } else { TestStdout::piped(100) };
        stdout.set_size(columns.into(), rows.into());
        let options = RenderOptions {
            stdout: Some(Rc::<TestStdout>::clone(&stdout)),
            stdin: Some(TestStdin::new()),
            patch_console: false,
            interactive: options.interactive.or(Some(is_tty)),
            ..options
        };
        Self { stdout, options, app: std::cell::RefCell::default() }
    }

    pub fn render(&self, element: impl IntoElement) {
        let mut app = self.app.borrow_mut();
        match &*app {
            Some(app) => app.rerender(element),
            None => *app = Some(render_with(element, self.options.clone())),
        }
    }

    fn app(&self) -> Instance {
        self.app.borrow().clone().expect("the app was rendered")
    }

    pub fn unmount(&self) {
        self.app().unmount();
    }

    pub fn clear(&self) {
        self.app().clear();
    }

    pub fn flush(&self) {
        self.app().wait_until_render_flush();
    }

    pub fn resize(&self, columns: usize, rows: usize) {
        self.stdout.resize(columns, rows);
    }

    /// Let some milliseconds pass.
    pub fn wait(&self, millis: u64) {
        advance(Duration::from_millis(millis));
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

/// Several tests that only differ in their arguments:
/// `cases! { check: fn first(1); fn second(2); }`.
macro_rules! cases {
    ($check:ident: $(fn $name:ident($($argument:expr),* $(,)?);)+) => {$(
        #[test]
        fn $name() {
            $check($($argument),*);
        }
    )+};
}
pub(crate) use cases;

/// Gets something out of a component.
pub struct Slot<T>(Rc<std::cell::RefCell<Option<T>>>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

/// Slots never change, only what is in them.
impl<T> PartialEq for Slot<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T: Clone> Slot<T> {
    pub fn new() -> Self {
        Self(Rc::default())
    }

    pub fn set(&self, value: T) {
        *self.0.borrow_mut() = Some(value);
    }

    pub fn try_get(&self) -> Option<T> {
        self.0.borrow().clone()
    }

    #[track_caller]
    pub fn get(&self) -> T {
        self.0.borrow().clone().expect("the component was rendered")
    }
}

/// Start an app in debug mode and let its effects run.
pub fn start(element: impl IntoElement) -> TestInstance {
    start_with(element, RenderOptions { debug: true, ..RenderOptions::default() })
}

pub fn start_concurrent(element: impl IntoElement) -> TestInstance {
    start_with(element, RenderOptions { debug: true, concurrent: true, ..RenderOptions::default() })
}

pub fn start_with(element: impl IntoElement, options: RenderOptions) -> TestInstance {
    set_default_color_level();
    set_default_platform();
    let app = testing::render_with(element, RenderOptions { patch_console: false, ..options });
    settle();
    app
}

/// Start an app with an output of another size or kind.
pub fn start_to(stdout: Rc<TestStdout>, element: impl IntoElement, options: RenderOptions) -> TestInstance {
    set_default_color_level();
    set_default_platform();
    testing::render_to(stdout, TestStdin::new(), element, RenderOptions { patch_console: false, ..options })
}

pub fn wait(millis: u64) {
    advance(Duration::from_millis(millis));
}
