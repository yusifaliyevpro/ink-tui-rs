//! Everything a typical app needs: `use ink_tui::prelude::*;`.
//!
//! `Box` is left out on purpose, so that the standard library's stays available. `jsx!` finds
//! Ink's `<Box>` without it.

pub use crate::components::{
    AriaRole, AriaState, ErrorBoundary, Fragment, Newline, Spacer, Static, StrictMode, Suspense, Text,
    Transform,
};
pub use crate::dom::{BoxMetrics, DomElement, ElementMetrics, measure_element};
pub use crate::error::{Error, Result};
pub use crate::event_loop::{Timer, set_interval, set_timeout, sleep, spawn, spawn_blocking};
pub use crate::render_to_string::render_to_string;
pub use crate::runtime::{
    Callback, Children, Component, Context, Dispatch, Element, EveryRender, IntoElement, Ref, Resource,
    SetState, Shared, StartTransition, create_context, flush_sync, start_transition, use_callback,
    use_context, use_deferred_value, use_effect, use_effect_event, use_id, use_insertion_effect,
    use_layout_effect, use_memo, use_reducer, use_ref, use_state, use_transition,
};
pub use crate::text::color::Color;
pub use crate::{component, jsx};
