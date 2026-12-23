//! The life of an app: from mounting to unmounting.

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use super::RenderOptions;
use super::animation::Animations;
use super::context::{APP, App, ROOT, RootNode};
use super::focus::Focus;
use super::frame::Frames;
use super::input::Input;
use super::options::RenderMetrics;
use super::root::AppRoot;
use super::throttle::Throttle;
use crate::dom::render::Renderer;
use crate::dom::{Dom, Host, after_commit};
use crate::env::{flag, is_in_ci};
use crate::error::{Error, Result};
use crate::event_loop::{Gate, Listeners, Timer, next_turn, set_immediate, set_timeout};
use crate::input::KittyMode;
use crate::input::kitty::resolve_flags;
use crate::runtime::{Element, Root, RootEvents, runtime};
use crate::terminal::cursor::CursorPosition;
use crate::terminal::escapes::{ENTER_ALTERNATE_SCREEN, EXIT_ALTERNATE_SCREEN, HIDE_CURSOR, SHOW_CURSOR};
use crate::terminal::log_update::{LogUpdate, LogUpdateOptions};
use crate::terminal::{InputStream, OutputStream, WindowSize, window_size};

/// How long to wait for the terminal to say that it supports the kitty keyboard protocol.
const KITTY_TIMEOUT: Duration = Duration::from_millis(200);

/// What an app ended with: a value passed to `exit_with`, if any, or an error.
pub(crate) type ExitResult = Result<Option<Rc<dyn Any>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Running,
    Unmounting,
    Unmounted,
}

#[derive(Default)]
struct Kitty {
    is_enabled: Cell<bool>,
    /// Kept to turn the protocol on again after a suspension.
    flags: Cell<Option<u8>>,
    /// Set while waiting for the terminal's answer.
    detection: Cell<Option<(Timer, u8)>>,
}

/// A running app. Hooks reach it through [`App`].
pub(crate) struct Ink {
    pub(super) this: Weak<Self>,
    pub id: u64,
    pub options: RenderOptions,
    pub stdin: Rc<dyn InputStream>,
    pub stdout: Rc<dyn OutputStream>,
    pub stderr: Rc<dyn OutputStream>,
    pub is_screen_reader_enabled: bool,
    pub is_interactive: bool,
    /// Milliseconds between frames, zero for no limit.
    pub render_throttle: f64,
    dom: Rc<RefCell<Dom>>,
    root: OnceCell<Rc<Root>>,
    renderer: RefCell<Renderer>,
    phase: Cell<Phase>,
    throttled_render: Option<Rc<Throttle>>,
    has_pending_render: Cell<bool>,
    pub(super) log: LogUpdate,
    pub(super) frames: Frames,
    pub(super) is_alternate_screen: Cell<bool>,
    pub(super) is_suspended: Cell<bool>,
    kitty: Kitty,
    pub input: Input,
    pub focus: Focus,
    pub animations: Animations,
    pub resize_listeners: Listeners<WindowSize>,
    /// Opens with the next frame.
    next_render: RefCell<Option<Rc<Gate>>>,
    exit: RefCell<ExitResult>,
    pub exited: Rc<Gate>,
}

thread_local! {
    static APPS: RefCell<HashMap<u64, Rc<Ink>>> = RefCell::default();
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

/// The app with this id, unless it has ended.
pub(crate) fn find(id: u64) -> Option<Rc<Ink>> {
    APPS.with_borrow(|apps| apps.get(&id).cloned())
}

/// The app that renders to a stream.
pub(super) fn find_by_stream(stream: &Rc<dyn OutputStream>) -> Option<Rc<Ink>> {
    APPS.with_borrow(|apps| apps.values().find(|ink| Rc::ptr_eq(&ink.stdout, stream)).cloned())
}

/// End every app of this thread right away, because the process is about to exit.
pub(crate) fn unmount_all() {
    let apps: Vec<Rc<Ink>> = APPS.with_borrow(|apps| apps.values().cloned().collect());
    for ink in apps {
        ink.unmount();
    }
}

impl Host for Ink {
    fn columns(&self) -> usize {
        self.window_size().columns
    }

    fn on_static_change(&self) {
        self.frames.forget_static();
    }

    fn on_static_render(&self) {
        self.render_frame();
    }

    fn on_render(&self) {
        match &self.throttled_render {
            Some(throttled) => {
                self.has_pending_render.set(true);
                throttled.call();
            }
            None => self.render_frame(),
        }
    }
}

impl Ink {
    pub fn new(
        options: RenderOptions,
        stdin: Rc<dyn InputStream>,
        stdout: Rc<dyn OutputStream>,
        stderr: Rc<dyn OutputStream>,
    ) -> Rc<Self> {
        let is_screen_reader_enabled =
            options.is_screen_reader_enabled.unwrap_or_else(|| flag("INK_SCREEN_READER"));
        let is_interactive = options.interactive.unwrap_or_else(|| !is_in_ci() && stdout.is_tty());
        let is_throttled = !options.debug && !is_screen_reader_enabled;
        let render_throttle = match options.max_fps {
            0 => 0.0,
            max_fps => (1000.0 / f64::from(max_fps)).ceil(),
        };
        let id = NEXT_ID.replace(NEXT_ID.get() + 1);

        let ink = Rc::new_cyclic(|this: &Weak<Self>| Self {
            this: Weak::clone(this),
            id,
            is_screen_reader_enabled,
            is_interactive,
            render_throttle: if is_throttled { render_throttle } else { 0.0 },
            dom: Rc::new(RefCell::new(Dom::new())),
            root: OnceCell::new(),
            renderer: RefCell::default(),
            phase: Cell::new(Phase::Running),
            throttled_render: is_throttled.then(|| {
                let this = Weak::clone(this);
                Throttle::new(render_throttle, move || {
                    if let Some(ink) = this.upgrade() {
                        ink.render_frame();
                    }
                })
            }),
            has_pending_render: Cell::default(),
            log: LogUpdate::new(
                Rc::clone(&stdout),
                LogUpdateOptions { is_incremental: options.incremental_rendering, shows_cursor: false },
            ),
            frames: Frames::new(window_size(&*stdout)),
            is_alternate_screen: Cell::default(),
            is_suspended: Cell::default(),
            kitty: Kitty::default(),
            input: Input::default(),
            focus: Focus::default(),
            animations: Animations::default(),
            resize_listeners: Listeners::default(),
            next_render: RefCell::default(),
            exit: RefCell::new(Ok(None)),
            exited: Rc::default(),
            options,
            stdin,
            stdout,
            stderr,
        });
        ink.start();
        super::console::patch(&ink);
        APPS.with_borrow_mut(|apps| apps.insert(id, Rc::clone(&ink)));
        ink
    }

    fn start(&self) {
        let events = RootEvents {
            on_commit: {
                let this = Weak::clone(&self.this);
                Box::new(move || {
                    if let Some(ink) = this.upgrade() {
                        after_commit(&ink.dom, &*ink);
                    }
                })
            },
            on_uncaught: {
                let this = Weak::clone(&self.this);
                Box::new(move |error| {
                    if let Some(ink) = this.upgrade() {
                        ink.exit(Err(error));
                    }
                })
            },
        };
        let root = runtime().create_root(Rc::clone(&self.dom), self.is_screen_reader_enabled, events);
        let _ = self.root.set(root);

        if self.options.alternate_screen && self.is_interactive && self.stdout.is_tty() {
            self.is_alternate_screen.set(true);
            self.write(ENTER_ALTERNATE_SCREEN);
            self.write(HIDE_CURSOR);
        }
        let this = Weak::clone(&self.this);
        self.stdout.set_resize_listener(Some(Rc::new(move || {
            if let Some(ink) = this.upgrade() {
                ink.on_resize();
            }
        })));
        self.init_kitty_keyboard();
        self.flush();
    }

    fn root(&self) -> &Rc<Root> {
        self.root.get().expect("the root is created together with the app")
    }

    pub fn is_unmounted(&self) -> bool {
        self.phase.get() == Phase::Unmounted
    }

    fn is_ending(&self) -> bool {
        self.phase.get() != Phase::Running
    }

    pub(super) fn is_unmounting(&self) -> bool {
        self.phase.get() == Phase::Unmounting
    }

    pub fn window_size(&self) -> WindowSize {
        window_size(&*self.stdout)
    }

    /// Streams may be gone already during shutdown, which is no reason to fail.
    pub(super) fn write(&self, data: &str) {
        let _ = self.stdout.write(data);
    }

    pub(super) fn flush(&self) {
        let _ = self.stdout.flush();
    }

    // ── Rendering ────────────────────────────────────────────────────

    /// Mount an element, or replace the one that is mounted.
    pub fn render(&self, element: Element) {
        if self.is_ending() {
            return;
        }
        let Some(ink) = self.this.upgrade() else { return };
        let tree = AppRoot { ink, children: ROOT.provider(Some(RootNode::new(&self.dom)), element) };
        let tree = APP.provider(App::new(self.id), Element::component(tree));
        if self.options.concurrent {
            runtime().update_root(self.root(), tree);
        } else {
            runtime().update_root_sync(self.root(), tree);
        }
    }

    fn calculate_layout(&self) {
        self.dom.borrow_mut().calculate_layout(self.window_size().columns);
    }

    fn on_resize(&self) {
        let size = self.window_size();
        if self.is_interactive {
            let last = self.frames.window_size.get();
            // A narrower terminal wraps the lines of the frame. A lower one drops rows below the cursor.
            let is_frame_damaged = size.columns < last.columns
                || (size.rows < last.rows && self.log.cursor_position().is_some());
            if is_frame_damaged {
                self.log.clear();
                self.frames.forget();
            }
            self.calculate_layout();
            let listeners = self.dom.borrow().layout_listeners();
            for listener in listeners {
                listener();
            }
            self.render_frame();
            self.frames.window_size.set(size);
        }
        self.resize_listeners.emit(&size);
    }

    fn render_frame(&self) {
        self.has_pending_render.set(false);
        if self.is_unmounted() {
            return;
        }
        // Whoever waits for a frame must not hang while there are none.
        if let Some(gate) = self.next_render.take() {
            gate.open();
        }
        // The terminal belongs to another program. Everything is drawn again afterwards.
        if self.is_suspended.get() {
            return;
        }
        if !self.is_unmounting() {
            self.frames.forget_if_cleared();
        }

        let start = Instant::now();
        // Runs custom transforms, which may panic.
        let draw = || self.renderer.borrow_mut().render(&self.dom.borrow(), self.is_screen_reader_enabled);
        let frame = match runtime().guard(draw) {
            Ok(frame) => frame,
            Err(error) => return self.fail(error),
        };
        let render_time = start.elapsed();
        self.show_frame(frame);
        self.flush();
        if let Some(on_render) = &self.options.on_render {
            on_render(RenderMetrics { render_time });
        }
    }

    /// End the app because it can't be drawn.
    fn fail(&self, error: Error) {
        if self.is_ending() {
            *self.exit.borrow_mut() = Err(error);
        } else {
            self.exit(Err(error));
        }
    }

    pub fn set_cursor_position(&self, position: Option<CursorPosition>) {
        self.frames.cursor.set(position);
        self.log.set_cursor_position(position);
    }

    fn settle_throttle(&self) {
        if let Some(throttled) = &self.throttled_render {
            if self.stdout.is_writable() {
                throttled.flush();
            } else {
                throttled.cancel();
            }
        }
    }

    /// Show pending updates now.
    pub fn flush_render(&self) {
        runtime().flush_sync_work();
        self.settle_throttle();
    }

    pub async fn wait_until_render_flush(self: Rc<Self>) {
        if !self.is_ending() {
            // Effects of the last render may still have to run and cause another one.
            next_turn().await;
        }
        if !self.is_ending() && self.options.concurrent && runtime().has_pending_work(self.root()) {
            let next_render = Rc::clone(self.next_render.borrow_mut().get_or_insert_default());
            Gate::any([next_render, Rc::clone(&self.exited)]).await;
        }
        if self.is_ending() {
            self.next_render.take();
            Gate::any([Rc::clone(&self.exited)]).await;
            return;
        }
        self.flush_render();
        if self.stdout.is_writable() {
            let written = Rc::new(Gate::default());
            let gate = Rc::clone(&written);
            self.stdout.on_flushed(Box::new(move || gate.open()));
            Gate::any([written]).await;
        } else {
            next_turn().await;
        }
    }

    // ── Kitty keyboard protocol ──────────────────────────────────────

    fn init_kitty_keyboard(&self) {
        let Some(options) = &self.options.kitty_keyboard else { return };
        if !self.stdin.is_tty() || !self.stdout.is_tty() {
            return;
        }
        let flags = resolve_flags(&options.flags);
        match options.mode {
            KittyMode::Disabled => {}
            KittyMode::Enabled => self.enable_kitty(flags),
            KittyMode::Auto if self.is_interactive => {
                // Terminals without the protocol ignore the question.
                let this = Weak::clone(&self.this);
                let on_timeout = move || {
                    if let Some(ink) = this.upgrade() {
                        ink.finish_kitty_detection(false);
                    }
                };
                self.kitty.detection.set(Some((set_timeout(on_timeout, KITTY_TIMEOUT), flags)));
                self.write("\x1b[?u");
            }
            KittyMode::Auto => {}
        }
    }

    pub(super) fn finish_kitty_detection(&self, is_supported: bool) {
        if let Some((timer, flags)) = self.kitty.detection.take() {
            timer.clear();
            if is_supported && !self.is_unmounted() {
                self.enable_kitty(flags);
                self.flush();
            }
        }
    }

    fn enable_kitty(&self, flags: u8) {
        self.write(&format!("\x1b[>{flags}u"));
        self.kitty.is_enabled.set(true);
        self.kitty.flags.set(Some(flags));
    }

    fn disable_kitty(&self) {
        if self.kitty.is_enabled.replace(false) {
            self.write("\x1b[<u");
        }
    }

    // ── Suspending ───────────────────────────────────────────────────

    /// Hand the terminal over to another program.
    pub fn begin_suspend(&self) -> Result {
        if !self.is_interactive {
            return Ok(());
        }
        if self.is_suspended.get() {
            return Err(Error::new(
                "The terminal is already suspended. Resume the current suspension before suspending again.",
            ));
        }
        self.finish_kitty_detection(false);
        self.is_suspended.set(true);
        if self.is_ending() {
            return Ok(());
        }
        self.settle_throttle();
        if self.stdout.is_writable() {
            self.log.clear();
            self.log.done();
            self.disable_kitty();
            if self.is_alternate_screen.get() {
                self.write(EXIT_ALTERNATE_SCREEN);
            }
        }
        let result = self.pause_input();
        self.flush();
        if result.is_err() {
            self.is_suspended.set(false);
            let _ = self.resume_input();
        }
        result
    }

    /// Take the terminal back and draw everything again.
    pub fn end_suspend(&self) {
        if !self.is_suspended.replace(false) || !self.is_interactive || self.is_ending() {
            return;
        }
        let _ = self.resume_input();
        if self.stdout.is_writable() {
            if self.is_alternate_screen.get() {
                self.write(ENTER_ALTERNATE_SCREEN);
                // In debug mode the next frame repeats the static output anyway.
                if !self.options.debug {
                    self.frames.replay_static(|output| self.write(output));
                }
            }
            if let Some(flags) = self.kitty.flags.get() {
                self.enable_kitty(flags);
            }
        }
        self.frames.forget();
        self.log.reset();
        self.calculate_layout();
        self.render_frame();
    }

    // ── Ending ───────────────────────────────────────────────────────

    /// What components call to end the app.
    pub fn exit(&self, result: ExitResult) {
        self.release_raw_mode();
        if self.is_ending() {
            return;
        }
        *self.exit.borrow_mut() = result;
        self.unmount();
    }

    pub fn exit_result(&self) -> ExitResult {
        self.exit.borrow().clone()
    }

    /// What was rendered last. In debug mode, frames also repeat all static output.
    pub fn last_frame(&self) -> String {
        let output = self.frames.output.borrow();
        if self.options.debug { self.frames.static_output.borrow().clone() + &output } else { output.clone() }
    }

    pub fn clear(&self) {
        if self.is_interactive && !self.options.debug {
            self.log.clear();
            self.frames.height.set(0);
            self.flush();
        }
    }

    pub fn unmount(&self) {
        if self.is_ending() {
            return;
        }
        self.phase.set(Phase::Unmounting);
        let can_write = self.stdout.is_writable();
        self.settle_throttle();
        if can_write {
            // A flushed frame was the last one. And drawing again would repeat static items.
            let needs_final_frame = self.throttled_render.is_none()
                || (!self.has_pending_render.get() && !self.frames.has_static.get());
            if needs_final_frame {
                self.calculate_layout();
                self.render_frame();
            }
        }
        // Set before anything else is written, because a stream may call back into the app.
        self.phase.set(Phase::Unmounted);
        super::console::restore(self);
        self.unmount_tree();

        self.stdout.set_resize_listener(None);
        self.finish_kitty_detection(false);
        if can_write {
            self.disable_kitty();
            if self.is_interactive && !self.options.debug {
                self.log.done();
            }
            // What was on the alternate screen is gone for good, as in other programs that use it.
            if self.is_alternate_screen.replace(false) {
                self.write(EXIT_ALTERNATE_SCREEN);
                self.write(SHOW_CURSOR);
            }
            if !self.is_interactive {
                // Without redrawing, the last frame is the only one that is ever shown.
                let last =
                    if self.options.debug { String::new() } else { self.frames.output.borrow().clone() };
                self.write(&(last + "\n"));
            }
            self.flush();
        }

        APPS.with_borrow_mut(|apps| apps.remove(&self.id));
        let exited = Rc::clone(&self.exited);
        if can_write {
            self.stdout.on_flushed(Box::new(move || exited.open()));
        } else {
            set_immediate(move || exited.open());
        }
    }

    fn unmount_tree(&self) {
        let rt = runtime();
        let root = self.root();
        rt.update_root_sync(root, Element::EMPTY);
        if rt.is_busy() {
            // Called from an effect or a component. The tree is taken down once that is done.
            let root = Rc::clone(root);
            set_immediate(move || runtime().remove_root(&root));
        } else {
            rt.remove_root(root);
        }
    }
}
