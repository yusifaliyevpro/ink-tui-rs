//! Ink for Rust: build terminal UIs with components, hooks and flexbox.

// The macros refer to this crate by name, in its own code too.
extern crate self as ink_tui;

#[doc(hidden)]
#[path = "private.rs"]
pub mod __private;
mod app;
pub mod components;
mod dom;
mod env;
mod error;
pub mod event_loop;
pub mod prelude;
mod render_to_string;
mod runtime;
pub mod style;
#[doc(hidden)]
pub mod text;

pub use components::{
    AriaRole, AriaState, Box, ErrorBoundary, Fragment, Newline, Spacer, Static, StrictMode, Suspense, Text,
    Transform,
};
pub use dom::{BoxMetrics, DomElement, ElementMetrics, measure_element};
pub use error::{Error, Origin, Result};
pub use event_loop::{Timer, set_interval, set_timeout, sleep, spawn, spawn_blocking};
pub use ink_tui_macros::{component, jsx};
pub use render_to_string::render_to_string;
pub use runtime::{
    Callback, CallbackFn, CallbackProp, Children, Component, Context, Dispatch, Element, EveryRender,
    IntoCleanup, IntoElement, IntoRender, Ref, Resource, SetState, Shared, StartTransition, create_context,
    flush_sync, start_transition, use_callback, use_callback_prop, use_context, use_deferred_value,
    use_effect, use_effect_event, use_id, use_insertion_effect, use_layout_effect, use_memo, use_reducer,
    use_ref, use_state, use_transition,
};
pub use text::color::{Color, ColorLevel, color_level, set_color_level};
