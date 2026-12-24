use std::rc::Rc;

use crate::app::focus::ACTIVE_FOCUS;
use crate::app::{App, use_app};
use crate::error::Result;
use crate::runtime::{use_context, use_effect, use_id};

/// Options for [`use_focus_with`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FocusOptions {
    /// Whether the component can be focused at the moment. It keeps its place either way.
    pub is_active: bool,
    /// Focus the component if nothing else is focused.
    pub auto_focus: bool,
    /// Lets other components focus this one with `focus(id)`.
    pub id: Option<String>,
}

impl Default for FocusOptions {
    fn default() -> Self {
        Self { is_active: true, auto_focus: false, id: None }
    }
}

/// The focus state of a component. Returned by [`use_focus`].
#[derive(Clone, Copy, PartialEq)]
pub struct Focus {
    /// Whether this component has the focus.
    pub is_focused: bool,
    app: App,
}

impl Focus {
    /// Focus the component with this id.
    pub fn focus(self, id: impl AsRef<str>) {
        if let Some(ink) = self.app.ink() {
            ink.focus.focus(id.as_ref());
        }
    }
}

/// Make a component focusable with Tab and Shift+Tab.
///
/// Components get the focus in the order in which they first appeared.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Item(label: String) -> Element {
///     let focus = use_focus();
///     jsx! { <Text inverse={focus.is_focused}>{label}</Text> }
/// }
/// ```
pub fn use_focus() -> Focus {
    use_focus_with(FocusOptions::default())
}

/// Like [`use_focus`], with options.
///
/// ```
/// # use ink_tui::prelude::*;
/// # #[component]
/// # fn Example() -> Element {
/// let focus = use_focus_with(FocusOptions { auto_focus: true, ..FocusOptions::default() });
/// # jsx! {}
/// # }
/// ```
pub fn use_focus_with(options: FocusOptions) -> Focus {
    let FocusOptions { is_active, auto_focus, id } = options;
    let app = use_app();
    let active_id = use_context(&ACTIVE_FOCUS);
    let generated_id = use_id();
    let id: Rc<str> = id.map_or(generated_id, Rc::from);

    let own_id = Rc::clone(&id);
    use_effect(
        move || {
            let ink = app.ink()?;
            ink.focus.add(&own_id, auto_focus);
            Some(move || ink.focus.remove(&own_id))
        },
        (Rc::clone(&id), auto_focus, app),
    );

    let own_id = Rc::clone(&id);
    use_effect(
        move || {
            let Some(ink) = app.ink() else { return };
            if is_active { ink.focus.activate(&own_id) } else { ink.focus.deactivate(&own_id) }
        },
        // A component that registers again is active until told otherwise.
        (is_active, Rc::clone(&id), auto_focus, app),
    );

    use_effect(
        move || -> Result<_> {
            let Some(ink) = app.ink().filter(|ink| is_active && ink.stdin.is_raw_mode_supported()) else {
                return Ok(None);
            };
            ink.set_raw_mode(true)?;
            Ok(Some(move || {
                let _ = ink.set_raw_mode(false);
            }))
        },
        (is_active, app),
    );

    Focus { is_focused: active_id.as_ref() == Some(&id), app }
}

/// Moves the focus between components. Returned by [`use_focus_manager`].
#[derive(Clone, PartialEq)]
pub struct FocusManager {
    /// Id of the focused component.
    pub active_id: Option<Rc<str>>,
    app: App,
}

impl FocusManager {
    fn with(&self, run: impl FnOnce(&crate::app::focus::Focus)) {
        if let Some(ink) = self.app.ink() {
            run(&ink.focus);
        }
    }

    /// Turn focus management on. It is on at the start.
    pub fn enable_focus(&self) {
        self.with(|focus| focus.enable());
    }

    /// Turn focus management off, which also takes the focus from the focused component.
    pub fn disable_focus(&self) {
        self.with(|focus| focus.disable());
    }

    /// Focus the next component, or the first one after the last.
    pub fn focus_next(&self) {
        self.with(|focus| focus.focus_next());
    }

    /// Focus the previous component, or the last one before the first.
    pub fn focus_previous(&self) {
        self.with(|focus| focus.focus_previous());
    }

    /// Focus the component with this id, if there is one.
    pub fn focus(&self, id: impl AsRef<str>) {
        self.with(|focus| focus.focus(id.as_ref()));
    }
}

/// Control the focus of all components.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Form() -> Element {
///     let manager = use_focus_manager();
///     use_effect(move || manager.focus("name"), ());
///     jsx! { <Text>"..."</Text> }
/// }
/// ```
pub fn use_focus_manager() -> FocusManager {
    FocusManager { active_id: use_context(&ACTIVE_FOCUS), app: use_app() }
}
