//! Port of the input handling in Ink's `App`: raw mode, pastes and passing on key presses.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use super::ink::Ink;
use crate::error::{Error, Result};
use crate::event_loop::{Listeners, Timer, queue_microtask, set_timeout};
use crate::input::keypress::{Keypress, parse_keypress};
use crate::input::parser::{InputEvent, InputParser, is_complete_control_sequence};
use crate::terminal::escapes::{DISABLE_PASTE, ENABLE_PASTE, SHOW_CURSOR};

/// How long to wait for the rest of an escape sequence before taking it as the escape key.
const PENDING_ESCAPE_DELAY: Duration = Duration::from_millis(20);

const RAW_MODE_ERROR: &str = "Raw mode is not supported on the current stdin, because it is not a terminal.
Check `use_stdin().is_raw_mode_supported()` before using `use_input` to prevent this error.";

#[derive(Default)]
pub(crate) struct Input {
    /// How many hooks need raw mode and pastes.
    raw_mode_count: Cell<usize>,
    paste_count: Cell<usize>,
    /// Raw mode is turned off in a microtask, unless another hook needs it by then.
    is_disable_pending: Cell<bool>,
    /// Another program has the terminal.
    is_paused: Cell<bool>,
    parser: RefCell<InputParser>,
    flush_timer: Cell<Option<Timer>>,
    pub key_listeners: Listeners<Keypress>,
    pub paste_listeners: Listeners<str>,
}

impl Ink {
    // ── Raw mode ─────────────────────────────────────────────────────

    fn is_raw_mode_in_use(&self) -> bool {
        self.input.raw_mode_count.get() > 0 || self.input.is_disable_pending.get()
    }

    fn enable_raw_mode(&self) -> Result {
        self.stdin.set_raw_mode(true)?;
        Ok(())
    }

    fn start_listening(&self) {
        let this = Weak::clone(&self.this);
        self.stdin.set_listener(Some(Rc::new(move |chunk| {
            if let Some(ink) = this.upgrade() {
                ink.on_input(chunk);
            }
        })));
    }

    fn stop_listening(&self) {
        self.input.parser.borrow_mut().reset();
        self.clear_flush_timer();
        self.stdin.set_listener(None);
    }

    fn disable_raw_mode(&self) {
        self.input.is_disable_pending.set(false);
        self.input.raw_mode_count.set(0);
        self.stop_listening();
        let _ = self.stdin.set_raw_mode(false);
    }

    /// Turn raw mode off for good if it is on.
    pub(super) fn release_raw_mode(&self) {
        if self.stdin.is_raw_mode_supported() && self.is_raw_mode_in_use() {
            self.disable_raw_mode();
        }
    }

    /// Ask for raw mode or stop needing it. It is on while anything needs it.
    pub fn set_raw_mode(&self, is_enabled: bool) -> Result {
        if !self.stdin.is_raw_mode_supported() {
            return Err(Error::new(RAW_MODE_ERROR));
        }
        let input = &self.input;
        let count = input.raw_mode_count.get();
        if is_enabled {
            if count == 0 {
                let is_still_on = input.is_disable_pending.replace(false);
                if !input.is_paused.get() {
                    if !is_still_on {
                        self.enable_raw_mode()?;
                    }
                    self.start_listening();
                }
            }
            input.raw_mode_count.set(count + 1);
            return Ok(());
        }

        if count == 0 {
            return Ok(());
        }
        input.raw_mode_count.set(count - 1);
        if count > 1 || input.is_paused.get() {
            return Ok(());
        }
        // Input stops at once, so that nothing pending reaches a component that takes over.
        self.stop_listening();
        input.is_disable_pending.set(true);
        let this = Weak::clone(&self.this);
        queue_microtask(move || {
            if let Some(ink) = this.upgrade().filter(|ink| ink.input.is_disable_pending.get()) {
                ink.disable_raw_mode();
            }
        });
        Ok(())
    }

    /// Have pasted text delivered in one piece while anything needs it.
    pub fn set_bracketed_paste_mode(&self, is_enabled: bool) {
        if !self.stdout.is_tty() {
            return;
        }
        let input = &self.input;
        let count = input.paste_count.get();
        let is_first_or_last = if is_enabled { count == 0 } else { count == 1 };
        if is_first_or_last && !input.is_paused.get() {
            self.write(if is_enabled { ENABLE_PASTE } else { DISABLE_PASTE });
            self.flush();
        }
        input.paste_count.set(if is_enabled { count + 1 } else { count.saturating_sub(1) });
    }

    /// Give input to another program. Hooks still count as needing raw mode and pastes.
    pub(super) fn pause_input(&self) -> Result {
        let input = &self.input;
        input.is_paused.set(true);
        if input.paste_count.get() > 0 && self.stdout.is_tty() {
            self.write(DISABLE_PASTE);
        }
        if self.stdin.is_raw_mode_supported() && self.is_raw_mode_in_use() {
            input.is_disable_pending.set(false);
            self.stop_listening();
            self.stdin.set_raw_mode(false)?;
        }
        Ok(())
    }

    pub(super) fn resume_input(&self) -> Result {
        let input = &self.input;
        input.is_paused.set(false);
        if self.stdin.is_raw_mode_supported() && input.raw_mode_count.get() > 0 {
            self.enable_raw_mode()?;
            self.start_listening();
        }
        if input.paste_count.get() > 0 && self.stdout.is_tty() {
            self.write(ENABLE_PASTE);
        }
        Ok(())
    }

    /// Leave the terminal as it was found.
    pub(super) fn restore_terminal(&self) {
        let can_write = self.stdout.is_writable() && self.stdout.is_tty();
        if self.is_interactive && can_write {
            self.write(SHOW_CURSOR);
        }
        self.release_raw_mode();
        if self.input.paste_count.replace(0) > 0 && can_write {
            self.write(DISABLE_PASTE);
        }
        self.flush();
    }

    // ── Events ───────────────────────────────────────────────────────

    fn clear_flush_timer(&self) {
        if let Some(timer) = self.input.flush_timer.take() {
            timer.clear();
        }
    }

    fn on_input(&self, chunk: &str) {
        self.clear_flush_timer();
        let events = self.input.parser.borrow_mut().push(chunk);
        for event in events {
            self.on_input_event(event);
        }
        if self.input.parser.borrow().has_pending_escape() {
            let this = Weak::clone(&self.this);
            let flush = move || {
                let Some(ink) = this.upgrade() else { return };
                ink.input.flush_timer.set(None);
                let pending = ink.input.parser.borrow_mut().flush_pending_escape();
                if let Some(pending) = pending {
                    ink.emit_key(&pending);
                }
            };
            self.input.flush_timer.set(Some(set_timeout(flush, PENDING_ESCAPE_DELAY)));
        }
    }

    fn on_input_event(&self, event: InputEvent) {
        match event {
            InputEvent::Paste(text) if self.input.paste_listeners.is_empty() => self.emit_key(&text),
            InputEvent::Paste(text) => self.input.paste_listeners.emit(&text),
            InputEvent::Key(sequence) => {
                if is_kitty_reply(&sequence) {
                    self.finish_kitty_detection(true);
                    return;
                }
                // Other replies of the terminal, and keys that `Key` has no field for, aren't text.
                if is_complete_control_sequence(&sequence) {
                    let key = parse_keypress(&sequence);
                    if !key.is_kitty_protocol && key.name.is_empty() {
                        return;
                    }
                }
                self.emit_key(&sequence);
            }
        }
    }

    fn emit_key(&self, sequence: &str) {
        let key = parse_keypress(sequence);
        if !key.is_release() {
            if self.options.exit_on_ctrl_c && key.ctrl && key.name == "c" {
                self.exit(Ok(None));
            } else if key.name == "escape" && !(key.shift || key.ctrl || key.meta || key.super_ || key.hyper)
            {
                self.focus.blur();
            }
        }
        self.input.key_listeners.emit(&key);
    }
}

/// `ESC [ ? digits u`
fn is_kitty_reply(sequence: &str) -> bool {
    sequence
        .strip_prefix("\x1b[?")
        .and_then(|rest| rest.strip_suffix('u'))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}
