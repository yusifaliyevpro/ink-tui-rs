use std::rc::Rc;

use super::Box as View;
use crate::error::Result;
use crate::runtime::{Component, Element, IntoElement, Shared, use_layout_effect, use_state};
use crate::style::{BoxStyle, Display, FlexDirection, Position};

/// Prints items permanently above everything else, such as finished tasks or log lines.
///
/// Every item is rendered once and then stays where it is. Only new items at the end of the list
/// are rendered, and changes to earlier ones are ignored.
///
/// ```
/// use ink_tui::prelude::*;
///
/// let tests = vec!["Test #1", "Test #2"];
/// let app = jsx! {
///     <>
///         <Static items={tests}>
///             {|test, _index| jsx! { <Text key={test} color="green">"✔ " {test}</Text> }}
///         </Static>
///         <Text>"Running..."</Text>
///     </>
/// };
/// ```
///
/// The list is copied on every render. Wrap long ones in an [`Rc`] or [`Shared`] to avoid that.
#[must_use]
pub struct Static<T: 'static> {
    items: Rc<Vec<T>>,
    style: BoxStyle,
    children: Option<RenderItem<T>>,
}

type RenderItem<T> = Rc<dyn Fn(T, usize) -> Element>;

/// Lists that [`Static`] accepts.
pub trait IntoItems<T> {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>>;
}

impl<T> IntoItems<T> for Vec<T> {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>> {
        Rc::new(self)
    }
}

impl<T: Clone> IntoItems<T> for &Vec<T> {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>> {
        Rc::new(self.clone())
    }
}

impl<T, const N: usize> IntoItems<T> for [T; N] {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>> {
        Rc::new(self.into())
    }
}

impl<T> IntoItems<T> for Rc<Vec<T>> {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>> {
        self
    }
}

impl<T> IntoItems<T> for Shared<Vec<T>> {
    /// Turn it into a shared list.
    fn into_items(self) -> Rc<Vec<T>> {
        self.into_rc()
    }
}

impl<T> Default for Static<T> {
    fn default() -> Self {
        Self { items: Rc::default(), style: BoxStyle::default(), children: None }
    }
}

impl<T: Clone> Static<T> {
    /// Without any items.
    pub fn new() -> Self {
        Self::default()
    }

    /// What to print. Only items that were added since the last time are printed.
    pub fn items(mut self, items: impl IntoItems<T>) -> Self {
        self.items = items.into_items();
        self
    }

    /// Styles for the box around the items.
    pub fn style(mut self, style: BoxStyle) -> Self {
        self.style = style;
        self
    }

    /// Renders one item, given the item and its index in the whole list.
    pub fn children<E: IntoElement>(mut self, render: impl Fn(T, usize) -> E + 'static) -> Self {
        self.children = Some(Rc::new(move |item, index| render(item, index).into_element()));
        self
    }
}

impl<T: Clone> IntoElement for Static<T> {
    fn into_element(self) -> Element {
        Element::component(self)
    }
}

impl<T: Clone> Component for Static<T> {
    fn render(&self) -> Result<Element> {
        let (index, set_index) = use_state(|| 0);
        let len = self.items.len();
        use_layout_effect(move || set_index.set(len), [len]);

        let new_items = self.items.get(index..).unwrap_or_default();
        let children: Vec<Element> = match &self.children {
            Some(render) => {
                new_items.iter().enumerate().map(|(n, item)| render(item.clone(), index + n)).collect()
            }
            None => Vec::new(),
        };
        let mut style = self.style.clone();
        style.position = style.position.or(Some(Position::Absolute));
        style.flex_direction = style.flex_direction.or(Some(FlexDirection::Column));
        if new_items.is_empty() {
            style.display = Some(Display::None);
        }
        Ok(View::from(style).into_static().child(children).into_element())
    }
}
