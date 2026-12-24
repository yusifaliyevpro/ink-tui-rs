//! What the macros' output needs. Not part of the public API.

pub use crate::app::console::{Console, print};

/// For the tests ported from Ink, some of which call internal functions.
pub mod internals {
    pub use crate::app::should_synchronize;
    pub use crate::dom::render::check_frames;
    pub use crate::input::keypress::{Keypress, parse_keypress};
    pub use crate::input::kitty::resolve_flags;
    pub use crate::input::parser::{InputEvent, InputParser, is_complete_control_sequence};
    pub use crate::terminal::cursor::{
        cursor_only_sequence, cursor_suffix, erase_frame, return_to_bottom, return_to_bottom_prefix,
    };
    pub use crate::terminal::line_update::line_update;
    pub use crate::terminal::log_update::{LogUpdate, LogUpdateOptions};
}

pub use crate::runtime::use_optional_callback_prop;
use crate::runtime::{Callback, CallbackFn, CallbackProp, Element, Kind, List, Str};

pub use crate::runtime::Constant;

/// Text that stands in the source code.
pub fn text(text: &'static str) -> Element {
    Element::new(Kind::Text(Str::Static(text)))
}

/// An empty list with room for what a loop gives.
pub fn list_for(items: &impl Iterator) -> Vec<Element> {
    // Iterators without an end say `usize::MAX`.
    Vec::with_capacity(items.size_hint().0.min(1024))
}

pub fn children<const N: usize>(children: [Element; N]) -> Element {
    List::from_iter(children).into_element()
}

/// Clones variables that are used as props. A trait of its own avoids the compiler's warnings about
/// clones that aren't needed.
pub trait ToProp: Clone {
    fn to_prop(&self) -> Self;
}

impl<T: Clone> ToProp for T {
    fn to_prop(&self) -> Self {
        self.clone()
    }
}

/// A required prop that was given.
pub struct Provided<T>(pub T);

#[diagnostic::on_unimplemented(
    message = "the required prop `{Self}` is missing",
    label = "the prop `{Self}` is missing here",
    note = "props can be made optional with `Option<T>` or `#[prop(default)]`"
)]
pub trait IsProvided<T> {
    fn take(self) -> T;
}

impl<T> IsProvided<T> for Provided<T> {
    fn take(self) -> T {
        self.0
    }
}

/// Markers that tell apart implementations which would overlap otherwise.
pub struct Direct;
pub struct Wrapped;
pub struct Existing;

/// `T` or `Option<T>`, for optional props.
#[diagnostic::on_unimplemented(message = "expected `{T}` or `Option<{T}>`, found `{Self}`")]
pub trait Optional<T, Marker> {
    fn optional(self) -> Option<T>;
}

impl<T> Optional<T, Direct> for T {
    fn optional(self) -> Option<T> {
        Some(self)
    }
}

impl<T> Optional<T, Wrapped> for Option<T> {
    fn optional(self) -> Option<T> {
        self
    }
}

/// Like [`Optional`], for types with useful conversions such as `&str` to `String`.
#[diagnostic::on_unimplemented(message = "expected `{T}` or `Option<{T}>`, found `{Self}`")]
pub trait IntoOptional<T, Marker> {
    fn into_optional(self) -> Option<T>;
}

impl<T, U: Into<T>> IntoOptional<T, Direct> for U {
    fn into_optional(self) -> Option<T> {
        Some(self.into())
    }
}

impl<T, U: Into<T>> IntoOptional<T, Wrapped> for Option<U> {
    fn into_optional(self) -> Option<T> {
        self.map(Into::into)
    }
}

#[diagnostic::on_unimplemented(
    message = "expected a function or a `Callback` with the signature `{S}`, found `{Self}`"
)]
pub trait IntoCallbackProp<S: 'static, Marker> {
    fn into_callback_prop(self) -> CallbackProp<S>;
}

impl<S: 'static, F: CallbackFn<S>> IntoCallbackProp<S, Direct> for F {
    fn into_callback_prop(self) -> CallbackProp<S> {
        CallbackProp::new(self)
    }
}

impl<S: 'static> IntoCallbackProp<S, Existing> for Callback<S> {
    fn into_callback_prop(self) -> CallbackProp<S> {
        self.into()
    }
}

#[diagnostic::on_unimplemented(
    message = "expected a function or a `Callback` with the signature `{S}`, or an `Option` of one, found `{Self}`"
)]
pub trait IntoOptionalCallbackProp<S: 'static, Marker> {
    fn into_optional_callback_prop(self) -> Option<CallbackProp<S>>;
}

impl<S: 'static, F: CallbackFn<S>> IntoOptionalCallbackProp<S, Direct> for F {
    fn into_optional_callback_prop(self) -> Option<CallbackProp<S>> {
        Some(CallbackProp::new(self))
    }
}

impl<S: 'static> IntoOptionalCallbackProp<S, Existing> for Callback<S> {
    fn into_optional_callback_prop(self) -> Option<CallbackProp<S>> {
        Some(self.into())
    }
}

impl<S: 'static, C: Into<CallbackProp<S>>> IntoOptionalCallbackProp<S, Wrapped> for Option<C> {
    fn into_optional_callback_prop(self) -> Option<CallbackProp<S>> {
        self.map(Into::into)
    }
}
