use std::rc::Rc;

use crate::dom::DomElement;
use crate::runtime::{Element, IntoElement, Kind, List, Ref};
use crate::style::{BoxStyle, IntoProp};

/// The basic building block of layouts, like `<div style="display: flex">` in the browser.
///
/// ```
/// use ink_tui::prelude::*;
///
/// let card = jsx! {
///     <Box borderStyle="round" paddingX={1}>
///         <Text>"Hello"</Text>
///     </Box>
/// };
/// assert_eq!(render_to_string(card, 9).unwrap(), "╭───────╮\n│ Hello │\n╰───────╯");
/// ```
///
/// The standard library's `Box` is not affected by this one: `jsx!` finds it on its own, and the
/// prelude does not export it. Without the macro, write `ink_tui::Box::new()`.
#[derive(Clone, Default)]
#[must_use]
pub struct Box {
    /// Shared from the start, so that this large struct never has to be moved.
    props: Rc<BoxProps>,
    children: List,
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct BoxProps {
    pub style: BoxStyle,
    pub aria: Aria,
    pub is_static: bool,
    pub node_ref: Option<Ref<Option<DomElement>>>,
}

/// What screen readers are told about a box.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct Aria {
    pub label: Option<Rc<str>>,
    pub is_hidden: bool,
    pub role: Option<AriaRole>,
    pub state: AriaState,
}

macro_rules! roles {
    ($($variant:ident = $name:literal),+ $(,)?) => {
        /// The kind of element a box stands for.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum AriaRole { $($variant),+ }

        impl AriaRole {
            pub fn parse(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }
        }
    };
}

roles! {
    Button = "button",
    Checkbox = "checkbox",
    Combobox = "combobox",
    List = "list",
    Listbox = "listbox",
    Listitem = "listitem",
    Menu = "menu",
    Menuitem = "menuitem",
    Option = "option",
    Progressbar = "progressbar",
    Radio = "radio",
    Radiogroup = "radiogroup",
    Tab = "tab",
    Tablist = "tablist",
    Table = "table",
    Textbox = "textbox",
    Timer = "timer",
    Toolbar = "toolbar",
}

impl IntoProp<AriaRole> for AriaRole {
    fn into_prop(self) -> Option<AriaRole> {
        Some(self)
    }
}

impl IntoProp<AriaRole> for Option<AriaRole> {
    fn into_prop(self) -> Option<AriaRole> {
        self
    }
}

impl IntoProp<AriaRole> for &str {
    fn into_prop(self) -> Option<AriaRole> {
        AriaRole::parse(self)
    }
}

/// The state of an interactive element.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AriaState {
    pub busy: bool,
    pub checked: bool,
    pub disabled: bool,
    pub expanded: bool,
    pub multiline: bool,
    pub multiselectable: bool,
    pub readonly: bool,
    pub required: bool,
    pub selected: bool,
}

impl Box {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn props(&mut self) -> &mut BoxProps {
        Rc::make_mut(&mut self.props)
    }

    pub(crate) fn into_static(mut self) -> Self {
        self.props().is_static = true;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Store the rendered element in a ref, for [`measure_element`](crate::measure_element) and
    /// [`use_box_metrics`](crate::use_box_metrics).
    pub fn node_ref(mut self, node_ref: impl Into<Option<Ref<Option<DomElement>>>>) -> Self {
        self.props().node_ref = node_ref.into();
        self
    }

    /// Text that screen readers get instead of the content.
    pub fn aria_label(mut self, label: impl IntoProp<Rc<str>>) -> Self {
        self.props().aria.label = label.into_prop();
        self
    }

    /// Hide the element from screen readers.
    pub fn aria_hidden(mut self, is_hidden: impl IntoProp<bool>) -> Self {
        self.props().aria.is_hidden = is_hidden.into_prop().unwrap_or(false);
        self
    }

    pub fn aria_role(mut self, role: impl IntoProp<AriaRole>) -> Self {
        self.props().aria.role = role.into_prop();
        self
    }

    pub fn aria_state(mut self, state: AriaState) -> Self {
        self.props().aria.state = state;
        self
    }
}

/// For styles that are put together separately, in place of spreading props.
impl From<BoxStyle> for Box {
    fn from(style: BoxStyle) -> Self {
        Self { props: Rc::new(BoxProps { style, ..BoxProps::default() }), children: List::default() }
    }
}

impl IntoElement for Box {
    fn into_element(self) -> Element {
        Element::new(Kind::Box { props: self.props, children: self.children.into_element() })
    }
}

/// Fills the space left along the main axis of its parent.
#[derive(Clone, Copy, Default)]
pub struct Spacer;

impl Spacer {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl IntoElement for Spacer {
    fn into_element(self) -> Element {
        Box::new().flex_grow(1).into_element()
    }
}
