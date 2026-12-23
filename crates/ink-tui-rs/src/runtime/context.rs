//! Values that reach components without being passed through every level.

use std::any::Any;
use std::rc::Rc;

use super::element::{Element, IntoElement, Kind, Provider};
use super::runtime;

/// Shares a value with a whole part of the tree.
///
/// ```
/// use ink_tui::prelude::*;
///
/// static THEME: Context<&str> = create_context(|| "light");
///
/// #[component]
/// fn Title() -> Element {
///     let theme = use_context(&THEME);
///     jsx! { <Text>{theme}</Text> }
/// }
///
/// let app = jsx! { <THEME value="dark"><Title /></THEME> };
/// assert_eq!(render_to_string(app, 80).unwrap(), "dark");
/// ```
pub struct Context<T: 'static> {
    default: fn() -> T,
}

/// Create a context. Store it in a `static`, and pass a function that returns the value to use when
/// there is no provider.
pub const fn create_context<T>(default: fn() -> T) -> Context<T> {
    Context { default }
}

impl<T: Clone + PartialEq> Context<T> {
    /// Provide a value to `children`. In `jsx!`, use the context as a tag instead.
    pub fn provider(&'static self, value: T, children: impl IntoElement) -> Element {
        Element::new(Kind::Provider(Provider {
            context: self.address(),
            value: Rc::new(value),
            are_equal: |a, b| match (a.downcast_ref::<T>(), b.downcast_ref::<T>()) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            },
            children: children.into_element(),
        }))
    }

    /// Statics never move, so the address identifies the context.
    fn address(&'static self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}

/// The value of the closest provider above, or the context's default.
pub fn use_context<T: Clone + PartialEq>(context: &'static Context<T>) -> T {
    let value: Option<Rc<dyn Any>> = runtime().read_context(context.address());
    value.and_then(|value| value.downcast_ref::<T>().cloned()).unwrap_or_else(context.default)
}
