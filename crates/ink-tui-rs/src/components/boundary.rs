use crate::error::Error;
use crate::runtime::{Element, ErrorBoundaryProps, IntoElement, Kind, List};
use std::rc::Rc;

/// Shows a fallback while something inside waits for a [`Resource`](crate::Resource).
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Message(message: Resource<String>) -> Result<Element> {
///     let message = message.read()?;
///     Ok(jsx! { <Text>{message}</Text> })
/// }
///
/// let message = Resource::new(async { "Hello".to_string() });
/// let app = jsx! {
///     <Suspense fallback={jsx! { <Text>"Loading..."</Text> }}>
///         <Message message={message} />
///     </Suspense>
/// };
/// ```
#[derive(Clone, Default)]
#[must_use]
pub struct Suspense {
    fallback: Element,
    children: List,
}

impl Suspense {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// What to show while something inside waits.
    pub fn fallback(mut self, fallback: impl IntoElement) -> Self {
        self.fallback = fallback.into_element();
        self
    }

    /// Add something inside.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for Suspense {
    fn into_element(self) -> Element {
        let children = self.children.into_element();
        Element::new(Kind::Suspense { fallback: self.fallback, children })
    }
}

/// Shows a fallback in place of components that fail.
///
/// Without one, an error in any component ends the app and shows where it happened.
#[must_use]
pub struct ErrorBoundary {
    props: ErrorBoundaryProps,
    children: List,
}

impl Default for ErrorBoundary {
    fn default() -> Self {
        let props = ErrorBoundaryProps { fallback: std::boxed::Box::new(|_| Element::EMPTY), on_error: None };
        Self { props, children: List::default() }
    }
}

impl ErrorBoundary {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// What to show instead of the failed components.
    pub fn fallback<E: IntoElement>(mut self, fallback: impl Fn(Error) -> E + 'static) -> Self {
        self.props.fallback = std::boxed::Box::new(move |error| fallback(error).into_element());
        self
    }

    /// Called once with the error, for example to log it.
    pub fn on_error(mut self, on_error: impl Fn(Error) + 'static) -> Self {
        self.props.on_error = Some(std::boxed::Box::new(on_error));
        self
    }

    /// Add something inside.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for ErrorBoundary {
    fn into_element(self) -> Element {
        let children = self.children.into_element();
        Element::new(Kind::ErrorBoundary { boundary: Rc::new(self.props), children })
    }
}

/// Finds mistakes in the components inside. In debug builds it renders them twice and runs their
/// effects twice, which shows side effects while rendering and missing cleanups.
#[derive(Clone, Default)]
#[must_use]
pub struct StrictMode {
    children: List,
}

impl StrictMode {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add something inside.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for StrictMode {
    fn into_element(self) -> Element {
        Element::new(Kind::StrictMode(self.children.into_element()))
    }
}

/// Groups children without a box around them. `<>...</>` is short for it.
#[derive(Clone, Default)]
#[must_use]
pub struct Fragment {
    children: List,
}

impl Fragment {
    /// Without anything inside.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add something inside.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for Fragment {
    fn into_element(self) -> Element {
        Element::fragment(self.children.into_element())
    }
}
