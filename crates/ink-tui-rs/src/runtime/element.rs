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
pub(crate) type Key = Str;

/// Text of an element, or its key. Nearly all of them are short enough to need no memory of their own.
#[derive(Clone)]
pub(crate) enum Str {
    /// Part of the program.
    Static(&'static str),
    Short(ShortStr),
    Shared(Rc<str>),
}

/// As much as fits without making [`Str`] larger.
#[derive(Clone, Copy, Default)]
pub(crate) struct ShortStr {
    length: u8,
    bytes: [u8; 22],
}

impl fmt::Write for ShortStr {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let start = usize::from(self.length);
        let end = start + text.len();
        self.bytes.get_mut(start..end).ok_or(fmt::Error)?.copy_from_slice(text.as_bytes());
        self.length = end as u8;
        Ok(())
    }
}

impl Str {
    /// The text of a number or anything else that can be displayed.
    pub fn display(value: &dyn fmt::Display) -> Self {
        let mut text = ShortStr::default();
        match fmt::write(&mut text, format_args!("{value}")) {
            Ok(()) => Self::Short(text),
            Err(_) => Self::Shared(Rc::from(value.to_string())),
        }
    }
}

impl From<&str> for Str {
    fn from(text: &str) -> Self {
        let mut short = ShortStr::default();
        match fmt::Write::write_str(&mut short, text) {
            Ok(()) => Self::Short(short),
            Err(_) => Self::Shared(Rc::from(text)),
        }
    }
}

impl std::ops::Deref for Str {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            Self::Static(text) => text,
            Self::Short(ShortStr { length, bytes }) => {
                std::str::from_utf8(&bytes[..usize::from(*length)]).unwrap_or_default()
            }
            Self::Shared(text) => text,
        }
    }
}

impl PartialEq for Str {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Short(a), Self::Short(b)) => a.length == b.length && a.bytes == b.bytes,
            _ => **self == **other,
        }
    }
}

impl Eq for Str {}

impl std::hash::Hash for Str {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

/// Children without a wrapper of their own. A few of them are kept in place.
#[derive(Clone)]
pub(crate) enum List {
    Short { length: u8, items: [Element; 4] },
    Long(Vec<Element>),
}

impl Default for List {
    fn default() -> Self {
        Self::Short { length: 0, items: [Element::EMPTY; 4] }
    }
}

impl std::ops::Deref for List {
    type Target = [Element];

    fn deref(&self) -> &[Element] {
        match self {
            Self::Short { length, items } => &items[..usize::from(*length)],
            Self::Long(items) => items,
        }
    }
}

impl List {
    pub fn push(&mut self, item: Element) {
        match self {
            Self::Short { length, items } => match items.get_mut(usize::from(*length)) {
                Some(slot) => {
                    *slot = item;
                    *length += 1;
                }
                None => {
                    let mut all = Vec::with_capacity(2 * items.len());
                    all.extend(items.iter_mut().map(std::mem::take));
                    all.push(item);
                    *self = Self::Long(all);
                }
            },
            Self::Long(items) => items.push(item),
        }
    }

    /// One child stays as it is, like in JSX.
    pub fn into_element(mut self) -> Element {
        match &mut self {
            Self::Short { length: 0, .. } => Element::EMPTY,
            Self::Short { length: 1, items: [item, ..] } => std::mem::take(item),
            _ => Element::new(Kind::List(self)),
        }
    }
}

impl FromIterator<Element> for List {
    fn from_iter<I: IntoIterator<Item = Element>>(items: I) -> Self {
        let items = items.into_iter();
        if items.size_hint().0 > 4 {
            return Self::Long(items.collect());
        }
        let mut list = Self::default();
        items.for_each(|item| list.push(item));
        list
    }
}

pub(crate) enum Kind {
    Text(Str),
    /// Such as the items of a loop.
    List(List),
    Fragment(Element),
    Component(Rc<dyn AnyComponent>),
    Box {
        props: Rc<BoxProps>,
        children: Element,
    },
    StyledText {
        props: TextProps,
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
    /// Return what to show for the current props and state.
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
    /// Return what to show for the current props and state.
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

    /// An element that renders a component.
    pub fn component(component: impl Component) -> Self {
        Self::new(Kind::Component(Rc::new(component)))
    }

    /// Children without a wrapper: `<>...</>`.
    pub fn fragment(children: impl IntoElement) -> Self {
        Self::new(Kind::Fragment(children.into_element()))
    }

    /// Give the element an identity among its siblings.
    #[must_use]
    pub fn with_key(self, key: impl fmt::Display) -> Self {
        let key = Some(Str::display(&key));
        match self.0 {
            None => Self::new(Kind::Fragment(Self::EMPTY)).with_key_rc(key),
            Some(_) => self.with_key_rc(key),
        }
    }

    fn with_key_rc(self, key: Option<Key>) -> Self {
        let Some(mut node) = self.0 else { return Self(None) };
        if let Some(own) = Rc::get_mut(&mut node) {
            own.key = key;
            return Self(Some(node));
        }
        // Shared elements keep their identity inside a keyed fragment.
        Self(Some(Rc::new(Node { key, kind: Kind::Fragment(Self(Some(node))) })))
    }

    /// Whether it shows nothing.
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
            Kind::Text(text) => write!(f, "{:?}", &**text),
            Kind::List(items) => f.debug_list().entries(items.iter()).finish(),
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
    /// Turn it into an element.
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
        Element::new(Kind::List(List::Long(self.into_iter().map(IntoElement::into_element).collect())))
    }
}

impl<T: IntoElement, const N: usize> IntoElement for [T; N] {
    fn into_element(self) -> Element {
        Element::new(Kind::List(self.into_iter().map(IntoElement::into_element).collect()))
    }
}

impl IntoElement for Rc<str> {
    fn into_element(self) -> Element {
        Element::new(Kind::Text(Str::Shared(self)))
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        Element::new(Kind::Text(self.into()))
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
                Element::new(Kind::Text(Str::display(&self)))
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
    /// Turn it into what `render` returns.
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
