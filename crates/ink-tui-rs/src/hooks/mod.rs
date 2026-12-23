//! Ink's hooks for input, focus, animation and the terminal.

mod animation;
mod box_metrics;
mod cursor;
mod focus;
mod input;
mod streams;
mod window_size;

pub use animation::{Animation, AnimationOptions, use_animation, use_animation_with};
pub use box_metrics::use_box_metrics;
pub use cursor::{Cursor, use_cursor};
pub use focus::{Focus, FocusManager, FocusOptions, use_focus, use_focus_manager, use_focus_with};
pub use input::{InputOptions, PasteOptions, use_input, use_input_with, use_paste, use_paste_with};
pub use streams::{Stderr, Stdin, Stdout, use_is_screen_reader_enabled, use_stderr, use_stdin, use_stdout};
pub use window_size::use_window_size;
