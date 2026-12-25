//! The unit of work: one node of the component tree, with its state.
//!
//! As in React, every rendered node has up to two fibers. One belongs to the tree on screen, the
//! other to the tree being rendered. A commit swaps their roles, and an abandoned render leaves the
//! tree on screen untouched.

use std::num::NonZeroU32;
use std::rc::Rc;

use super::element::{Element, Kind};
use super::hooks::Hook;
use super::lanes::Lanes;
use super::resource::Suspender;
use crate::dom::NodeId;
use crate::error::Error;
use crate::text::color::Color;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct FiberId(NonZeroU32);

impl FiberId {
    fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}

/// Work a commit has to do for a fiber.
pub(crate) mod flags {
    pub const PLACEMENT: u16 = 1 << 0;
    pub const UPDATE: u16 = 1 << 1;
    pub const DELETION: u16 = 1 << 2;
    pub const REF: u16 = 1 << 3;
    pub const PASSIVE: u16 = 1 << 4;
    pub const VISIBILITY: u16 = 1 << 5;
    /// Event handlers to swap in before anything else runs.
    pub const EVENT: u16 = 1 << 6;
    pub const CALLBACK: u16 = 1 << 7;
    /// New in strict mode, so its effects run twice.
    pub const STRICT: u16 = 1 << 8;
    /// Render the fallback this time.
    pub const DID_CAPTURE: u16 = 1 << 9;
    /// A box or text with new props. Unlike [`UPDATE`], it has no layout effects.
    pub const HOST_UPDATE: u16 = 1 << 10;

    pub const MUTATION: u16 = PLACEMENT | UPDATE | HOST_UPDATE | DELETION | REF | VISIBILITY;
    pub const LAYOUT: u16 = UPDATE | REF | VISIBILITY | CALLBACK | STRICT;
}

/// What sort of fiber an element turns into. Siblings are matched by this and their key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tag {
    Root,
    Component(std::any::TypeId),
    Box,
    /// `Text` and `Transform`, which are both text to the layout.
    StyledText,
    Transform,
    Text,
    Fragment,
    Provider(usize),
    Suspense,
    Offscreen,
    ErrorBoundary,
    StrictMode,
}

impl Tag {
    pub fn of(element: &Element) -> Self {
        let Some(node) = element.node() else { return Self::Fragment };
        match &node.kind {
            Kind::Root => Self::Root,
            Kind::Component(component) => Self::Component(component.as_any().type_id()),
            Kind::Box { .. } => Self::Box,
            Kind::StyledText { .. } => Self::StyledText,
            Kind::Transform { .. } => Self::Transform,
            Kind::Text(_) => Self::Text,
            Kind::List(_) | Kind::Fragment(_) => Self::Fragment,
            Kind::Provider(provider) => Self::Provider(provider.context),
            Kind::Suspense { .. } => Self::Suspense,
            Kind::Offscreen { .. } => Self::Offscreen,
            Kind::ErrorBoundary { .. } => Self::ErrorBoundary,
            Kind::StrictMode(_) => Self::StrictMode,
        }
    }

    pub fn is_host(self) -> bool {
        matches!(self, Self::Box | Self::StyledText | Self::Transform)
    }

    /// Has a node in the DOM.
    pub fn has_node(self) -> bool {
        self.is_host() || self == Self::Text
    }

    pub fn is_text_container(self) -> bool {
        matches!(self, Self::StyledText | Self::Transform)
    }
}

/// A list that both fibers of a node share. Most nodes have none, and then it takes no memory.
pub(crate) struct SharedList<T>(Option<Rc<Vec<T>>>);

impl<T> Clone for SharedList<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for SharedList<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> From<Vec<T>> for SharedList<T> {
    fn from(items: Vec<T>) -> Self {
        Self((!items.is_empty()).then(|| Rc::new(items)))
    }
}

impl<T> std::ops::Deref for SharedList<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.0.as_ref().map_or(&[], |items| items.as_slice())
    }
}

#[derive(Default)]
pub(crate) struct Boundary {
    /// What a suspended boundary waits for.
    pub suspenders: Vec<Rc<dyn Suspender>>,
    /// The error an error boundary shows.
    pub error: Option<Error>,
    /// The boundary's own error handler was told about the error.
    pub has_reported_error: bool,
    /// Lives as long as the boundary, for callbacks that may come too late.
    pub token: Rc<()>,
}

pub(crate) struct Fiber {
    pub tag: Tag,
    /// Describes what this fiber renders now.
    pub element: Element,
    /// Describes what it rendered last.
    pub memoized: Element,

    pub parent: Option<FiberId>,
    pub child: Option<FiberId>,
    pub sibling: Option<FiberId>,
    pub alternate: Option<FiberId>,
    pub index: u32,

    pub flags: u16,
    pub subtree_flags: u16,
    /// Boxed like everything that most fibers don't need, to keep them small.
    #[allow(clippy::box_collection)]
    pub deletions: Option<Box<Vec<FiberId>>>,
    /// Pending updates here and below.
    pub lanes: Lanes,
    pub child_lanes: Lanes,

    pub hooks: SharedList<Hook>,
    /// Contexts this component read, by address.
    pub contexts: SharedList<usize>,
    pub context_changed: bool,

    pub node: Option<NodeId>,
    /// Background color that children inherit, for boxes and text.
    pub background: Color,

    /// A suspense boundary showing its fallback, or hidden offscreen content.
    pub is_suspended: bool,
    pub is_strict: bool,
    /// Only for suspense and error boundaries.
    pub boundary: Option<Box<Boundary>>,
}

impl Fiber {
    /// The error that an error boundary shows.
    pub fn error(&self) -> Option<&Error> {
        self.boundary.as_ref()?.error.as_ref()
    }

    pub fn boundary_mut(&mut self) -> &mut Boundary {
        self.boundary.get_or_insert_default()
    }

    pub fn new(element: Element, lanes: Lanes) -> Self {
        let tag = Tag::of(&element);
        Self {
            tag,
            element,
            memoized: Element::EMPTY,
            parent: None,
            child: None,
            sibling: None,
            alternate: None,
            index: 0,
            flags: 0,
            subtree_flags: 0,
            deletions: None,
            lanes,
            child_lanes: Lanes::NONE,
            hooks: SharedList::default(),
            contexts: SharedList::default(),
            context_changed: false,
            node: None,
            background: Color::Unset,
            is_suspended: false,
            is_strict: false,
            boundary: matches!(tag, Tag::Suspense | Tag::ErrorBoundary).then(Box::default),
        }
    }
}

#[derive(Default)]
pub(crate) struct Fibers {
    slots: Vec<Option<Fiber>>,
    free: Vec<FiberId>,
}

impl Fibers {
    pub fn insert(&mut self, fiber: Fiber) -> FiberId {
        if let Some(id) = self.free.pop() {
            self.slots[id.index()] = Some(fiber);
            return id;
        }
        self.slots.push(Some(fiber));
        FiberId(
            u32::try_from(self.slots.len())
                .ok()
                .and_then(NonZeroU32::new)
                .expect("there are not that many fibers"),
        )
    }

    /// Two different fibers at once, the second one to change it.
    pub fn pair(&mut self, first: FiberId, second: FiberId) -> (&Fiber, &mut Fiber) {
        let slots = self.slots.get_disjoint_mut([first.index(), second.index()]);
        match slots {
            Ok([Some(first), Some(second)]) => (first, second),
            _ => panic!("the fibers are in use and different"),
        }
    }

    pub fn remove(&mut self, id: FiberId) -> Option<Fiber> {
        let fiber = self.slots[id.index()].take()?;
        self.free.push(id);
        Some(fiber)
    }

    /// The closest box or text around a fiber.
    pub fn host_parent(&self, id: FiberId) -> Option<&Fiber> {
        let mut next = self[id].parent;
        while let Some(parent) = next {
            let parent = &self[parent];
            if parent.tag.is_host() {
                return Some(parent);
            }
            next = parent.parent;
        }
        None
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }
}

impl std::ops::Index<FiberId> for Fibers {
    type Output = Fiber;

    fn index(&self, id: FiberId) -> &Fiber {
        self.slots[id.index()].as_ref().expect("the fiber is in use")
    }
}

impl std::ops::IndexMut<FiberId> for Fibers {
    fn index_mut(&mut self, id: FiberId) -> &mut Fiber {
        self.slots[id.index()].as_mut().expect("the fiber is in use")
    }
}
