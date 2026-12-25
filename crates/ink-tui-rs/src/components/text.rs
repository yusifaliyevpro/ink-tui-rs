use std::rc::Rc;

use crate::runtime::{Element, IntoElement, Kind, List, TextChild, TextContent};
use crate::style::{IntoProp, TextWrap};
use crate::text::color::Color;

/// Displays text, and styles it.
///
/// ```
/// use ink_tui::prelude::*;
///
/// let greeting = jsx! { <Text color="green" bold>"I am green"</Text> };
/// ```
#[derive(Clone, Default)]
#[must_use]
pub struct Text {
    props: TextProps,
    children: List<TextChild>,
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct TextProps {
    pub color: Color,
    pub background_color: Option<Color>,
    pub dim_color: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub inverse: bool,
    pub wrap: TextWrap,
    pub aria_label: Option<Rc<str>>,
    pub aria_hidden: bool,
}

impl TextProps {
    /// Whether anything but the background is set.
    pub fn is_styled(&self) -> bool {
        self.color != Color::Unset
            || self.dim_color
            || self.bold
            || self.italic
            || self.underline
            || self.strikethrough
            || self.inverse
    }
}

macro_rules! flags {
    ($($(#[$meta:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$meta])*
        pub fn $name(mut self, value: impl IntoProp<bool>) -> Self {
            self.props.$name = value.into_prop().unwrap_or(false);
            self
        }
    )+};
}

impl Text {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add text, or another `Text`.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_text_child());
        self
    }

    /// Color of the text: a name, a hex value, `rgb(...)` or `ansi256(...)`.
    pub fn color(mut self, color: impl IntoProp<Color>) -> Self {
        self.props.color = color.into_prop().unwrap_or_default();
        self
    }

    /// Inherited from the closest box or text around it when unset.
    pub fn background_color(mut self, color: impl IntoProp<Color>) -> Self {
        self.props.background_color = color.into_prop();
        self
    }

    /// How to fit text that is wider than its container.
    pub fn wrap(mut self, wrap: impl IntoProp<TextWrap>) -> Self {
        self.props.wrap = wrap.into_prop().unwrap_or_default();
        self
    }

    /// Text that screen readers get instead of the content.
    pub fn aria_label(mut self, label: impl IntoProp<Rc<str>>) -> Self {
        self.props.aria_label = label.into_prop();
        self
    }

    flags! {
        /// Make the color less bright.
        dim_color,
        /// Make the text bold.
        bold,
        /// Make the text italic.
        italic,
        /// Underline the text.
        underline,
        /// Cross the text out.
        strikethrough,
        /// Swap the text and background colors.
        inverse,
        /// Hide the text from screen readers.
        aria_hidden,
    }
}

impl IntoElement for Text {
    fn into_element(self) -> Element {
        let content = TextContent::from(self.children);
        // Like Ink, text without children takes no space at all.
        if content.is_empty() && self.props.aria_label.is_none() {
            return Element::EMPTY;
        }
        Element::new(Kind::StyledText { props: self.props, content })
    }
}

/// Adds one or more line breaks inside [`Text`].
#[derive(Clone)]
#[must_use]
pub struct Newline {
    count: usize,
}

impl Default for Newline {
    fn default() -> Self {
        Self { count: 1 }
    }
}

impl Newline {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of line breaks, 1 unless set.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }
}

impl IntoElement for Newline {
    fn into_element(self) -> Element {
        Text::new().child("\n".repeat(self.count)).into_element()
    }
}

/// Changes the text of its children line by line, for example to add a gradient or a link.
///
/// The function gets each line with its styles and its index. It must not change the text's
/// dimensions, or the layout will be off.
#[derive(Clone, Default)]
#[must_use]
pub struct Transform {
    transform: Option<TransformFn>,
    label: Option<Rc<str>>,
    children: List<TextChild>,
}

#[derive(Clone)]
pub(crate) struct TransformFn(Rc<dyn Fn(&str, usize) -> String>);

impl PartialEq for TransformFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl TransformFn {
    pub fn call(&self, line: &str, index: usize) -> String {
        (self.0)(line, index)
    }
}

impl Transform {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// Change each line. The function gets the line and its number.
    pub fn transform(mut self, transform: impl Fn(&str, usize) -> String + 'static) -> Self {
        self.transform = Some(TransformFn(Rc::new(transform)));
        self
    }

    /// Text that screen readers get instead of the content.
    pub fn accessibility_label(mut self, label: impl IntoProp<Rc<str>>) -> Self {
        self.label = label.into_prop();
        self
    }

    /// Add text, or another `Text`.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_text_child());
        self
    }
}

impl IntoElement for Transform {
    fn into_element(self) -> Element {
        let content = TextContent::from(self.children);
        if content.is_empty() && self.label.is_none() {
            return Element::EMPTY;
        }
        Element::new(Kind::Transform { transform: self.transform, label: self.label, content })
    }
}
