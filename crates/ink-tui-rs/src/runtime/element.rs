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

/// Something inside of a text.
#[doc(hidden)]
#[derive(Clone)]
pub enum TextChild {
    /// Text that needs no element of its own.
    Plain(TextPiece),
    Element(Element),
}

#[derive(Clone)]
pub struct TextPiece(pub(crate) Str);

impl Default for TextChild {
    fn default() -> Self {
        Self::Element(Element::EMPTY)
    }
}

impl TextChild {
    fn is_plain(&self) -> bool {
        match self {
            Self::Plain(_) => true,
            Self::Element(element) => element.is_plain_text(),
        }
    }

    fn push_to(&self, out: &mut impl fmt::Write) -> fmt::Result {
        match self {
            Self::Plain(text) => out.write_str(&text.0),
            Self::Element(element) => element.write_plain_text(out),
        }
    }
}

/// What is inside of a text element.
#[derive(Clone)]
pub(crate) enum TextContent {
    /// Nothing but strings, which are kept as one. They need neither elements nor fibers.
    Plain(Str),
    Children(Element),
}

impl TextContent {
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Children(children) if children.is_empty())
    }
}

impl From<List<TextChild>> for TextContent {
    fn from(mut list: List<TextChild>) -> Self {
        match &mut *list {
            [] => return Self::Children(Element::EMPTY),
            [TextChild::Plain(text)] => return Self::Plain(text.0.clone()),
            [TextChild::Element(element)] if element.is_empty() || !element.is_plain_text() => {
                return Self::Children(std::mem::take(element));
            }
            _ => {}
        }
        if list.iter().all(TextChild::is_plain) {
            let mut short = ShortStr::default();
            if list.iter().all(|child| child.push_to(&mut short).is_ok()) {
                return Self::Plain(Str::Short(short));
            }
            let mut long = String::new();
            let is_complete = list.iter().all(|child| child.push_to(&mut long).is_ok());
            debug_assert!(is_complete, "strings have room for everything");
            return Self::Plain(Str::Shared(Rc::from(long)));
        }
        // Every child keeps its position, which decides about the state of components among them.
        let children = list.iter_mut().map(|child| match std::mem::take(child) {
            TextChild::Plain(text) => Element::new(Kind::Text(text.0)),
            TextChild::Element(element) => element,
        });
        Self::Children(children.collect::<List>().into_element())
    }
}

/// Children without a wrapper of their own. A few of them are kept in place.
#[derive(Clone)]
pub(crate) enum List<T = Element> {
    Short { length: u8, items: [T; 4] },
    Long(Vec<T>),
}

impl<T: Default> Default for List<T> {
    fn default() -> Self {
        Self::Short { length: 0, items: Default::default() }
    }
}

impl<T> std::ops::DerefMut for List<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        match self {
            Self::Short { length, items } => &mut items[..usize::from(*length)],
            Self::Long(items) => items,
        }
    }
}

impl<T> std::ops::Deref for List<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        match self {
            Self::Short { length, items } => &items[..usize::from(*length)],
            Self::Long(items) => items,
        }
    }
}

impl<T: Default> List<T> {
    pub fn push(&mut self, item: T) {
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
}

impl List {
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
        content: TextContent,
    },
    Transform {
        transform: Option<TransformFn>,
        label: Option<Rc<str>>,
        content: TextContent,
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

    /// Whether there is nothing but strings.
    pub(crate) fn is_plain_text(&self) -> bool {
        self.0.as_ref().is_none_or(|node| match &node.kind {
            Kind::Text(_) => true,
            Kind::List(items) => items.iter().all(Self::is_plain_text),
            Kind::Fragment(children) => children.is_plain_text(),
            _ => false,
        })
    }

    /// Write the strings of plain text.
    fn write_plain_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        match self.0.as_ref().map(|node| &node.kind) {
            Some(Kind::Text(text)) => out.write_str(text),
            Some(Kind::List(items)) => items.iter().try_for_each(|item| item.write_plain_text(out)),
            Some(Kind::Fragment(children)) => children.write_plain_text(out),
            _ => Ok(()),
        }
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

impl fmt::Debug for TextContent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain(text) => write!(f, "{:?}", &**text),
            Self::Children(children) => children.fmt(f),
        }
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
            Kind::StyledText { content, .. } => f.debug_tuple("Text").field(content).finish(),
            Kind::Transform { content, .. } => f.debug_tuple("Transform").field(content).finish(),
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

    /// Put it into a text. Strings and numbers need no element for that.
    #[doc(hidden)]
    fn into_text_child(self) -> TextChild
    where
        Self: Sized,
    {
        TextChild::Element(self.into_element())
    }

    /// The same without giving it up.
    #[doc(hidden)]
    fn to_text_child(&self) -> TextChild
    where
        Self: Clone + Sized,
    {
        self.clone().into_text_child()
    }
}

/// For everything that is text: an element with it, or only the text for a `Text`.
macro_rules! text_element {
    ($self:ident => $text:expr) => {
        fn into_element($self) -> Element {
            Element::new(Kind::Text($text))
        }

        fn into_text_child($self) -> TextChild {
            TextChild::Plain(TextPiece($text))
        }
    };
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

    fn into_text_child(self) -> TextChild {
        self.to_text_child()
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

    fn into_text_child(self) -> TextChild {
        self.map(IntoElement::into_text_child).unwrap_or_default()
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
    text_element!(self => Str::Shared(self));
}

impl IntoElement for &str {
    text_element!(self => self.into());
}

impl IntoElement for String {
    text_element!(self => self.as_str().into());

    fn to_element(&self) -> Element {
        self.as_str().into_element()
    }

    fn to_text_child(&self) -> TextChild {
        self.as_str().into_text_child()
    }
}

impl IntoElement for Cow<'_, str> {
    text_element!(self => (*self).into());
}

macro_rules! display_elements {
    ($($type:ty),+) => {$(
        impl IntoElement for $type {
            text_element!(self => Str::display(&self));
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
