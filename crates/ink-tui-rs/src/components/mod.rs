//! Ink's components as builders. `jsx!` expands to these.

mod boundary;
mod text;
mod view;

pub use boundary::{ErrorBoundary, Fragment, StrictMode, Suspense};
pub use text::{Newline, Text, Transform};
pub(crate) use text::{TextProps, TransformFn};
pub(crate) use view::BoxProps;
pub use view::{AriaRole, AriaState};
pub use view::{Box, Spacer};
