//! Ink for Rust: build terminal UIs with components, hooks and flexbox.

#![doc(html_logo_url = "https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/icon.svg")]
#![warn(missing_docs)]

// The macros refer to this crate by name, in its own code too.
extern crate self as ink_tui;

#[doc(hidden)]
#[path = "private.rs"]
pub mod __private;
pub mod ansi;
mod app;
pub mod components;
mod dom;
mod env;
mod error;
pub mod event_loop;
mod hooks;
mod input;
pub mod prelude;
mod render_to_string;
mod runtime;
pub mod style;
mod terminal;
pub mod testing;
#[doc(hidden)]
pub mod text;

pub use app::{
    App, Instance, RenderMetrics, RenderOptions, TerminalSuspension, exit_process, render, render_with,
    use_app,
};
pub use components::{
    AriaRole, AriaState, Box, ErrorBoundary, Fragment, Newline, Spacer, Static, StrictMode, Suspense, Text,
    Transform,
};
pub use dom::{BoxMetrics, DomElement, ElementMetrics, measure_element};
pub use error::{Error, Origin, Result};
pub use event_loop::{Sender, Task, Timer, channel, set_interval, set_timeout, sleep, spawn, spawn_blocking};
pub use hooks::{
    Animation, AnimationOptions, Cursor, Focus, FocusManager, FocusOptions, InputOptions, PasteOptions,
    Stderr, Stdin, Stdout, use_animation, use_animation_with, use_box_metrics, use_cursor, use_focus,
    use_focus_manager, use_focus_with, use_input, use_input_with, use_is_screen_reader_enabled, use_paste,
    use_paste_with, use_stderr, use_stdin, use_stdout, use_window_size,
};
pub use ink_tui_macros::{component, jsx};
pub use input::{Key, KeyEventType, KittyFlag, KittyKeyboardOptions, KittyMode, kitty_modifiers};
pub use render_to_string::render_to_string;
pub use runtime::{
    Callback, CallbackFn, CallbackProp, Children, Component, Context, Dispatch, Element, EveryRender,
    IntoCleanup, IntoElement, IntoRender, Ref, Resource, SetState, Shared, StartTransition, create_context,
    flush_sync, start_transition, use_callback, use_callback_prop, use_context, use_deferred_value,
    use_effect, use_effect_event, use_id, use_insertion_effect, use_layout_effect, use_memo, use_reducer,
    use_ref, use_state, use_transition,
};
pub use terminal::{CursorPosition, InputListener, InputStream, OutputStream, WindowSize};
pub use text::color::{Color, ColorLevel, color_level, set_color_level};

/// Compiles and runs the examples in the documents of the repository.
#[cfg(doctest)]
mod documents {
    #[doc = include_str!("../../../docs/migrating-from-ink.md")]
    struct MigrationGuide;

    #[doc = include_str!("../../../README.md")]
    struct Readme;
}
