//! Descriptions of what to render, and everything that can be used as a child.

use std::any::Any;
use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;

use crate::components::{BoxProps, TextProps, TransformFn};
use crate::error::{Error, Result};

/// A piece of UI, as returned by components. Cloning is cheap.
///
/// Two elements are equal when they are the same element. React compares elements the same way to
/// decide whether a part of the tree can be skipped.
#[derive(Clone, Default)]
pub struct Element(Option<Rc<Node>>);

/// What a component receives as its `children`.
pub type Children = Element;

pub(crate) struct Node {
    pub key: Option<Key>,
    pub kind: Kind,
}

/// Tells siblings apart when a list changes.
pub(crate) type Key = Rc<str>;

pub(crate) enum Kind {
    Text(Rc<str>),
    /// Children without a wrapper of their own, such as the items of a loop.
    List(Vec<Element>),
    Fragment(Element),
    Component(Rc<dyn AnyComponent>),
    Box {
        props: Rc<BoxProps>,
        children: Element,
    },
    StyledText {
        props: Rc<TextProps>,
        children: Element,
    },
    Transform {
        transform: Option<TransformFn>,
        label: Option<Rc<str>>,
        children: Element,
    },
    Provider(Provider),
    Suspense {
        fallback: Element,
        children: Element,
    },
    /// Content of a suspense boundary, kept but hidden while the fallback shows.
    Offscreen {
        is_hidden: bool,
        children: Element,
    },
    ErrorBoundary {
        boundary: Rc<ErrorBoundaryProps>,
        children: Element,
    },
    StrictMode(Element),
    Root,
}

pub(crate) struct Provider {
    /// Address of the context's static.
    pub context: usize,
    pub value: Rc<dyn Any>,
    pub are_equal: fn(&dyn Any, &dyn Any) -> bool,
    pub children: Element,
}

pub(crate) struct ErrorBoundaryProps {
    pub fallback: std::boxed::Box<dyn Fn(Error) -> Element>,
    pub on_error: Option<std::boxed::Box<dyn Fn(Error)>>,
}

/// A component with its props. `#[component]` implements this for a struct holding the props.
pub trait Component: 'static {
    fn render(&self) -> Result<Element>;

    /// Skip rendering when the props didn't change. Only memoized components return true.
    fn is_unchanged(&self, next: &Self) -> bool
    where
        Self: Sized,
    {
        let _ = next;
        false
    }
}

pub(crate) trait AnyComponent {
    fn render(&self) -> Result<Element>;
    fn is_unchanged(&self, next: &dyn AnyComponent) -> bool;
    fn as_any(&self) -> &dyn Any;
    fn name(&self) -> &'static str;
}

impl<C: Component> AnyComponent for C {
    fn render(&self) -> Result<Element> {
        Component::render(self)
    }

    fn is_unchanged(&self, next: &dyn AnyComponent) -> bool {
        next.as_any().downcast_ref::<C>().is_some_and(|next| Component::is_unchanged(self, next))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    /// The type's name without modules and type parameters.
    fn name(&self) -> &'static str {
        let name = std::any::type_name::<C>();
        let name = name.split('<').next().unwrap_or(name);
        name.rsplit("::").next().unwrap_or(name)
    }
}

impl Element {
    /// Renders nothing.
    pub const EMPTY: Self = Self(None);

    pub(crate) fn new(kind: Kind) -> Self {
        Self(Some(Rc::new(Node { key: None, kind })))
    }

    pub fn component(component: impl Component) -> Self {
        Self::new(Kind::Component(Rc::new(component)))
    }

    /// Children without a wrapper: `<>...</>`.
    pub fn fragment(children: impl IntoElement) -> Self {
        Self::new(Kind::Fragment(children.into_element()))
    }

    /// Give the element an identity among its siblings.
    #[must_use]
    pub fn with_key(self, key: impl ToString) -> Self {
        let key = Some(Rc::from(key.to_string()));
        match self.0 {
            None => Self::new(Kind::Fragment(Self::EMPTY)).with_key_rc(key),
            Some(_) => self.with_key_rc(key),
        }
    }

    fn with_key_rc(self, key: Option<Key>) -> Self {
        let Some(node) = self.0 else { return Self(None) };
        match Rc::try_unwrap(node) {
            Ok(node) => Self(Some(Rc::new(Node { key, ..node }))),
            // Shared elements keep their identity inside a keyed fragment.
            Err(node) => Self(Some(Rc::new(Node { key, kind: Kind::Fragment(Self(Some(node))) }))),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub(crate) fn node(&self) -> Option<&Rc<Node>> {
        self.0.as_ref()
    }

    pub(crate) fn key(&self) -> Option<&Key> {
        self.0.as_ref()?.key.as_ref()
    }

    pub(crate) fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Children collected by a builder. One child stays as it is, like in JSX.
    pub(crate) fn from_children(mut children: Vec<Self>) -> Self {
        match children.len() {
            0 => Self::EMPTY,
            1 => children.pop().unwrap_or_default(),
            _ => Self::new(Kind::List(children)),
        }
    }
}

impl PartialEq for Element {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(node) = &self.0 else { return f.write_str("Empty") };
        match &node.kind {
            Kind::Text(text) => write!(f, "{text:?}"),
            Kind::List(items) => f.debug_list().entries(items).finish(),
            Kind::Fragment(children) => f.debug_tuple("Fragment").field(children).finish(),
            Kind::Component(_) => f.write_str("Component"),
            Kind::Box { children, .. } => f.debug_tuple("Box").field(children).finish(),
            Kind::StyledText { children, .. } => f.debug_tuple("Text").field(children).finish(),
            Kind::Transform { children, .. } => f.debug_tuple("Transform").field(children).finish(),
            Kind::Provider(provider) => f.debug_tuple("Provider").field(&provider.children).finish(),
            Kind::Suspense { children, .. } => f.debug_tuple("Suspense").field(children).finish(),
            Kind::Offscreen { children, .. } => f.debug_tuple("Offscreen").field(children).finish(),
            Kind::ErrorBoundary { children, .. } => f.debug_tuple("ErrorBoundary").field(children).finish(),
            Kind::StrictMode(children) => f.debug_tuple("StrictMode").field(children).finish(),
            Kind::Root => f.write_str("Root"),
        }
    }
}

/// Everything that can be rendered: elements, text, numbers, options and lists.
///
/// As in React, `bool` and `()` render nothing.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be rendered",
    label = "not a valid child",
    note = "children can be elements, strings, numbers, `Option` and `Vec` of those",
    note = "to show any other value, turn it into text first, for example with `format!(\"{{value}}\")`"
)]
pub trait IntoElement {
    fn into_element(self) -> Element;

    /// Render a value without giving it up. `jsx!` does this for variables.
    fn to_element(&self) -> Element
    where
        Self: Clone + Sized,
    {
        self.clone().into_element()
    }
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl<T: IntoElement + Clone> IntoElement for &T {
    fn into_element(self) -> Element {
        self.to_element()
    }
}

impl IntoElement for () {
    fn into_element(self) -> Element {
        Element::EMPTY
    }
}

impl IntoElement for bool {
    fn into_element(self) -> Element {
        Element::EMPTY
    }
}

impl<T: IntoElement> IntoElement for Option<T> {
    fn into_element(self) -> Element {
        self.map(IntoElement::into_element).unwrap_or_default()
    }
}

impl<T: IntoElement> IntoElement for Vec<T> {
    fn into_element(self) -> Element {
        Element::new(Kind::List(self.into_iter().map(IntoElement::into_element).collect()))
    }
}

impl<T: IntoElement, const N: usize> IntoElement for [T; N] {
    fn into_element(self) -> Element {
        Element::new(Kind::List(self.into_iter().map(IntoElement::into_element).collect()))
    }
}

impl IntoElement for Rc<str> {
    fn into_element(self) -> Element {
        Element::new(Kind::Text(self))
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        Element::new(Kind::Text(Rc::from(self)))
    }
}

impl IntoElement for String {
    fn into_element(self) -> Element {
        self.as_str().into_element()
    }

    fn to_element(&self) -> Element {
        self.as_str().into_element()
    }
}

impl IntoElement for Cow<'_, str> {
    fn into_element(self) -> Element {
        (*self).into_element()
    }
}

macro_rules! display_elements {
    ($($type:ty),+) => {$(
        impl IntoElement for $type {
            fn into_element(self) -> Element {
                self.to_string().into_element()
            }
        }
    )+};
}

display_elements!(char, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

/// What a component function may return: anything renderable, or a [`Result`] of it.
#[diagnostic::on_unimplemented(
    message = "a component can't return `{Self}`",
    note = "components return `Element` or `Result<Element>`"
)]
pub trait IntoRender {
    fn into_render(self) -> Result<Element>;
}

impl<T: IntoElement> IntoRender for T {
    fn into_render(self) -> Result<Element> {
        Ok(self.into_element())
    }
}

impl<T: IntoElement> IntoRender for Result<T> {
    fn into_render(self) -> Result<Element> {
        self.map(IntoElement::into_element)
    }
}
