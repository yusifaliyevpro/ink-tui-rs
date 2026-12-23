//! Running apps: port of Ink's `ink.tsx` and `App.tsx`.

mod animation;
pub(crate) mod console;
pub(crate) mod context;
mod error_overview;
pub(crate) mod focus;
mod frame;
pub(crate) mod ink;
mod input;
mod instance;
mod options;
mod root;
mod throttle;

pub use context::{App, TerminalSuspension, use_app};
pub(crate) use frame::set_is_windows;
pub use frame::should_synchronize;
pub use instance::{Instance, exit_process, render, render_with};
pub use options::{RenderMetrics, RenderOptions};
