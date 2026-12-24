use std::rc::Rc;

use crate::input::KittyKeyboardOptions;
use crate::terminal::{InputStream, OutputStream};

/// How long rendering a frame took.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RenderMetrics {
    /// How long it took to draw the frame.
    pub render_time: std::time::Duration,
}

/// Options for [`render_with`](crate::render_with), named like Ink's.
///
/// ```
/// use ink_tui::RenderOptions;
///
/// let options = RenderOptions { alternate_screen: true, max_fps: 60, ..RenderOptions::default() };
/// ```
#[derive(Clone)]
pub struct RenderOptions {
    /// Where to render to, the terminal by default.
    pub stdout: Option<Rc<dyn OutputStream>>,
    /// Where input comes from, the terminal by default.
    pub stdin: Option<Rc<dyn InputStream>>,
    /// Where errors go. Defaults to the process's standard error.
    pub stderr: Option<Rc<dyn OutputStream>>,
    /// Write every update below the previous one instead of replacing it.
    pub debug: bool,
    /// Exit when Ctrl+C is pressed. In raw mode the terminal doesn't do that by itself.
    pub exit_on_ctrl_c: bool,
    /// Print the output of [`ink_tui::println!`](crate::println) and its siblings above the app.
    pub patch_console: bool,
    /// Called after every frame.
    pub on_render: Option<Rc<dyn Fn(RenderMetrics)>>,
    /// Render for screen readers. Set by `INK_SCREEN_READER=true` unless given.
    pub is_screen_reader_enabled: Option<bool>,
    /// Limits how often the screen is updated.
    pub max_fps: u32,
    /// Rewrite only what changed on each line. Reduces flicker in apps that update often.
    pub incremental_rendering: bool,
    /// Render updates in the background. Needed for transitions to be interruptible.
    pub concurrent: bool,
    /// Support for more keys and modifiers in terminals that have the kitty keyboard protocol.
    pub kitty_keyboard: Option<KittyKeyboardOptions>,
    /// Whether the app can redraw and gets input. Detected unless given: false in CI and when the
    /// output isn't a terminal.
    pub interactive: Option<bool>,
    /// Render on a screen of its own, like `vim` does. What was visible before comes back on exit.
    pub alternate_screen: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            stdout: None,
            stdin: None,
            stderr: None,
            debug: false,
            exit_on_ctrl_c: true,
            patch_console: true,
            on_render: None,
            is_screen_reader_enabled: None,
            max_fps: 30,
            incremental_rendering: false,
            concurrent: false,
            kitty_keyboard: None,
            interactive: None,
            alternate_screen: false,
        }
    }
}
