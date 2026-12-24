//! Everything a typical app needs: `use ink_tui::prelude::*;`.
//!
//! `Box` is left out on purpose, so that the standard library's stays available. `jsx!` finds
//! Ink's `<Box>` without it.

pub use crate::app::{App, Instance, RenderOptions, exit_process, render, render_with, use_app};
pub use crate::components::{
    AriaRole, AriaState, ErrorBoundary, Fragment, Newline, Spacer, Static, StrictMode, Suspense, Text,
    Transform,
};
pub use crate::dom::{BoxMetrics, DomElement, ElementMetrics, measure_element};
pub use crate::error::{Error, Result};
pub use crate::event_loop::{Task, Timer, channel, set_interval, set_timeout, sleep, spawn, spawn_blocking};
pub use crate::hooks::{
    AnimationOptions, FocusOptions, InputOptions, PasteOptions, use_animation, use_animation_with,
    use_box_metrics, use_cursor, use_focus, use_focus_manager, use_focus_with, use_input, use_input_with,
    use_is_screen_reader_enabled, use_paste, use_paste_with, use_stderr, use_stdin, use_stdout,
    use_window_size,
};
pub use crate::input::Key;
pub use crate::render_to_string::render_to_string;
pub use crate::runtime::{
    Callback, Children, Component, Context, Dispatch, Element, EveryRender, IntoElement, Ref, Resource,
    SetState, Shared, StartTransition, create_context, flush_sync, start_transition, use_callback,
    use_context, use_deferred_value, use_effect, use_effect_event, use_id, use_insertion_effect,
    use_layout_effect, use_memo, use_reducer, use_ref, use_state, use_transition,
};
pub use crate::terminal::{CursorPosition, WindowSize};
pub use crate::text::color::Color;
pub use crate::{component, jsx};
