use std::io;
use std::rc::Rc;

/// Where an app is rendered to. The default is the terminal.
///
/// Implement it to render somewhere else, for example over a network connection.
pub trait OutputStream {
    /// Write text.
    fn write(&self, data: &str) -> io::Result<()>;

    /// Called once everything that belongs together was written.
    fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    /// Whether this is a terminal. Otherwise nothing is ever redrawn, and only the last frame is
    /// written.
    fn is_tty(&self) -> bool {
        false
    }

    /// Width in columns, if known.
    fn columns(&self) -> Option<usize> {
        None
    }

    /// Height in rows, if known.
    fn rows(&self) -> Option<usize> {
        None
    }

    /// False once the other side is gone. Nothing is written from then on.
    fn is_writable(&self) -> bool {
        true
    }

    /// Set what to call when the size changes, or stop calling it with `None`.
    fn set_resize_listener(&self, listener: Option<Rc<dyn Fn()>>) {
        let _ = listener;
    }

    /// Call `callback` once everything written so far has arrived. Must not call it right away.
    fn on_flushed(&self, callback: Box<dyn FnOnce()>) {
        crate::event_loop::queue_microtask(callback);
    }
}

/// Receives pieces of input. Characters are never split, but escape sequences can be.
pub type InputListener = Rc<dyn Fn(&str)>;

/// Where an app gets its input from. The default is the terminal.
pub trait InputStream {
    /// Whether it is a terminal. Apps are only interactive if it is.
    fn is_tty(&self) -> bool {
        false
    }

    /// In raw mode every key press is delivered at once and isn't shown on screen. Hooks such as
    /// [`use_input`](crate::use_input) need it.
    fn is_raw_mode_supported(&self) -> bool {
        self.is_tty()
    }

    /// Turn raw mode on or off, in which keys arrive at once and aren't shown.
    fn set_raw_mode(&self, is_enabled: bool) -> io::Result<()>;

    /// Start delivering input, or stop with `None`. No input may be consumed while stopped, because
    /// it can belong to another program then.
    fn set_listener(&self, listener: Option<InputListener>);
}
