//! Putting frames on screen, and other output around them.

use std::cell::{Cell, RefCell};

use super::ink::Ink;
use crate::dom::render::Frame;
use crate::terminal::cursor::CursorPosition;
use crate::terminal::escapes::{BEGIN_SYNC, END_SYNC, ERASE_DOWN, HOME_AND_ERASE_DOWN, cursor_to, cursor_up};
use crate::terminal::{OutputStream, WindowSize};
use crate::text::wrap::{WrapMode, wrap_ansi};

/// What was shown so far.
pub(super) struct Frames {
    /// The last frame as it was rendered, and as it was written.
    pub output: RefCell<String>,
    written: RefCell<String>,
    pub height: Cell<usize>,
    /// Everything `<Static>` printed. Only kept where it has to be printed again: in debug mode, and
    /// on the alternate screen, which has no scrollback.
    pub static_output: RefCell<String>,
    pub has_static: Cell<bool>,
    pub cursor: Cell<Option<CursorPosition>>,
    /// Size of the terminal when the last frame was written.
    pub window_size: Cell<WindowSize>,
    /// Windows scrolls when the last cell of the screen is written, unlike other terminals. Moving
    /// relative to the cursor would be off by a row then, so full screens are always redrawn.
    is_windows: bool,
}

thread_local! {
    static IS_WINDOWS: Cell<bool> = const { Cell::new(cfg!(windows)) };
}

/// Lets tests run with the behavior of the other platforms.
pub(crate) fn set_is_windows(is_windows: bool) {
    IS_WINDOWS.set(is_windows);
}

impl Frames {
    pub fn new(window_size: WindowSize) -> Self {
        Self {
            output: RefCell::default(),
            written: RefCell::default(),
            height: Cell::default(),
            static_output: RefCell::default(),
            has_static: Cell::default(),
            cursor: Cell::default(),
            window_size: Cell::new(window_size),
            is_windows: IS_WINDOWS.get(),
        }
    }

    fn set(&self, output: String, written: String, height: usize) {
        *self.output.borrow_mut() = output;
        *self.written.borrow_mut() = written;
        self.height.set(height);
    }

    /// The last frame is no longer on screen.
    pub fn forget(&self) {
        self.set(String::new(), String::new(), 0);
    }

    pub fn forget_static(&self) {
        self.static_output.borrow_mut().clear();
        self.has_static.set(false);
    }

    /// After `clear()` the next frame has to be written even when it is the same.
    pub fn forget_if_cleared(&self) {
        if self.height.get() == 0 && !self.output.borrow().is_empty() {
            self.written.borrow_mut().clear();
        }
    }

    pub fn replay_static(&self, write: impl FnOnce(&str)) {
        let output = self.static_output.borrow().clone();
        if !output.is_empty() {
            write(&output);
        }
    }

    /// Whether the next frame can't be drawn relative to the last one.
    fn needs_full_clear(&self, viewport: usize, height: usize, is_unmounting: bool) -> bool {
        let last = self.height.get();
        let was_fullscreen = last >= viewport;
        if self.is_windows && (was_fullscreen || height >= viewport) {
            return true;
        }
        let is_shrinking = viewport < self.window_size.get().rows;
        // Part of the frame is out of reach, in the scrollback.
        last > viewport
            || (height > viewport && last > 0)
            // The frame that fills the screen gets shorter, loses rows or is the last one.
            || (was_fullscreen && (height < viewport || is_shrinking || is_unmounting))
    }
}

/// Whether frames are wrapped in the sequences that make terminals draw them at once.
pub fn should_synchronize(stdout: &dyn OutputStream, is_interactive: bool) -> bool {
    stdout.is_tty() && is_interactive
}

impl Ink {
    /// Run `write` so that everything it writes appears on screen at once.
    fn synchronized(&self, write: impl FnOnce()) {
        let is_synchronized = should_synchronize(&*self.stdout, self.is_interactive);
        if is_synchronized {
            self.write(BEGIN_SYNC);
        }
        write();
        if is_synchronized {
            self.write(END_SYNC);
        }
    }

    pub(super) fn show_frame(&self, Frame { output, height, static_output }: Frame) {
        let frames = &self.frames;
        if self.options.debug {
            if !static_output.is_empty() {
                frames.static_output.borrow_mut().push_str(&static_output);
                frames.has_static.set(true);
            }
            let everything = frames.static_output.borrow().clone() + &output;
            frames.set(output.clone(), output, height);
            self.write(&everything);
        } else if !self.is_interactive {
            if !static_output.is_empty() {
                self.write(&static_output);
            }
            let written = output.clone() + "\n";
            frames.set(output, written, height);
        } else if self.is_screen_reader_enabled {
            self.synchronized(|| self.show_for_screen_reader(output, &static_output));
        } else {
            if !static_output.is_empty() {
                frames.has_static.set(true);
                self.keep_static(&static_output);
            }
            self.show_interactive(output, height, &static_output);
        }
    }

    fn keep_static(&self, output: &str) {
        if self.is_alternate_screen.get() {
            self.frames.static_output.borrow_mut().push_str(output);
        }
    }

    fn show_for_screen_reader(&self, output: String, static_output: &str) {
        let columns = self.window_size().columns;
        let wrapped = wrap_ansi(&output, columns as f64, WrapMode::Word);
        if static_output.is_empty() && wrapped == *self.frames.written.borrow() {
            return;
        }
        self.log.clear();
        if !static_output.is_empty() {
            self.write(static_output);
            self.keep_static(static_output);
        }
        self.write(&wrapped);
        let height = if wrapped.is_empty() { 0 } else { wrapped.split('\n').count() };
        // The cursor stays at the end, where screen readers expect it.
        self.log.set_cursor_position(None);
        self.log.sync(&wrapped);
        self.frames.set(output, wrapped, height);
    }

    fn show_interactive(&self, output: String, height: usize, static_output: &str) {
        let frames = &self.frames;
        let is_tty = self.stdout.is_tty();
        let size = self.window_size();
        let viewport = if is_tty { size.rows } else { 24 };
        // A line break after a full screen would scroll it.
        let written = if is_tty && height >= viewport { output.clone() } else { output.clone() + "\n" };

        let last_viewport = frames.window_size.get().rows;
        let needs_full_clear = is_tty && frames.needs_full_clear(viewport, height, self.is_unmounting());
        frames.window_size.set(WindowSize { rows: viewport, ..frames.window_size.get() });

        let is_unchanged = written == *frames.written.borrow() && !self.log.is_cursor_dirty();
        if !needs_full_clear && static_output.is_empty() && is_unchanged {
            return;
        }
        // Components that didn't render again still want their cursor.
        self.log.set_cursor_position(frames.cursor.get());

        if needs_full_clear {
            self.synchronized(|| {
                if self.is_alternate_screen.get() {
                    let statics = frames.static_output.borrow().clone();
                    self.write(&format!("{HOME_AND_ERASE_DOWN}{statics}{written}"));
                } else if frames.height.get() >= viewport {
                    let erase = self.erase_full_screen(viewport, last_viewport);
                    self.write(&format!("{erase}{static_output}{written}"));
                } else {
                    // What is above the frame scrolls away on its own.
                    self.log.clear();
                    self.write(&format!("{static_output}{written}"));
                }
                self.log.sync(&written);
            });
        } else if !static_output.is_empty() {
            self.synchronized(|| {
                self.log.clear();
                self.write(static_output);
                self.log.render(&written);
            });
        } else if self.log.will_render(&written) {
            self.synchronized(|| {
                self.log.render(&written);
            });
        } else {
            self.log.render(&written);
        }
        frames.set(output, written, height);
    }

    /// Erase a frame that fills the screen.
    fn erase_full_screen(&self, viewport: usize, last_viewport: usize) -> String {
        match self.log.cursor_position() {
            // The terminal got lower and dropped rows below the cursor instead of scrolling. The top
            // of the frame is then found from the cursor, as there may be other output above it.
            Some(cursor) if !self.frames.is_windows && viewport < last_viewport => {
                let up = if cursor.y > 0 { cursor_up(cursor.y) } else { String::new() };
                format!("{up}{}{ERASE_DOWN}", cursor_to(0))
            }
            _ => HOME_AND_ERASE_DOWN.to_owned(),
        }
    }

    // ── Other output ─────────────────────────────────────────────────

    /// Draw the last frame again after something else was written.
    fn restore_last_output(&self) {
        let written = self.frames.written.borrow().clone();
        if self.is_screen_reader_enabled {
            self.write(&written);
            self.log.set_cursor_position(None);
            self.log.sync(&written);
            return;
        }
        self.log.set_cursor_position(self.frames.cursor.get());
        let written = if written.is_empty() { self.frames.output.borrow().clone() + "\n" } else { written };
        self.log.render(&written);
    }

    fn write_above(&self, data: &str, write: impl FnOnce(&str)) {
        if self.is_unmounted() || self.is_suspended.get() {
            return;
        }
        if self.options.debug || !self.is_interactive {
            write(data);
        } else {
            self.synchronized(|| {
                self.log.clear();
                write(data);
                self.restore_last_output();
            });
        }
        self.flush();
    }

    /// Everything that is shown again after other output in debug mode.
    fn debug_output(&self) -> String {
        self.frames.static_output.borrow().clone() + &self.frames.output.borrow()
    }

    /// Print something above the app.
    pub fn write_to_stdout(&self, data: &str) {
        self.write_above(data, |data| {
            if self.options.debug {
                self.write(&(data.to_owned() + &self.debug_output()));
            } else {
                self.write(data);
            }
        });
    }

    pub fn write_to_stderr(&self, data: &str) {
        self.write_above(data, |data| {
            // The erased frame has to be gone before another stream writes.
            self.flush();
            let _ = self.stderr.write(data);
            let _ = self.stderr.flush();
            if self.options.debug {
                self.write(&self.debug_output());
            }
        });
    }
}
