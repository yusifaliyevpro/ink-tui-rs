//! Talking to a terminal: streams, escape sequences and frame updates.

pub(crate) mod cursor;
pub(crate) mod escapes;
pub(crate) mod line_update;
pub(crate) mod log_update;
mod stream;
pub(crate) mod system;

pub use cursor::CursorPosition;
pub use stream::{InputListener, InputStream, OutputStream};

/// Size of the terminal window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WindowSize {
    /// Width in cells.
    pub columns: usize,
    /// Height in cells.
    pub rows: usize,
}

/// Size of the terminal behind a stream. Port of Ink's `getWindowSize`.
pub(crate) fn window_size(stdout: &dyn OutputStream) -> WindowSize {
    let known = |size: Option<usize>| size.filter(|size| *size > 0);
    let (columns, rows) = (known(stdout.columns()), known(stdout.rows()));
    if let (Some(columns), Some(rows)) = (columns, rows) {
        return WindowSize { columns, rows };
    }
    let fallback = system::size();
    WindowSize {
        columns: columns.or(fallback.map(|(columns, _)| columns)).unwrap_or(80),
        rows: rows.or(fallback.map(|(_, rows)| rows)).unwrap_or(24),
    }
}
