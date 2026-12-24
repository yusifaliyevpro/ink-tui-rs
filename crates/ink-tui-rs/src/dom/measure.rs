//! Port of Ink's `measure-element` and the element handles that refs hold.

use std::cell::RefCell;
use std::rc::Weak;

use yoga_layout::PhysicalEdge;

use super::{Dom, NodeId};

/// A rendered [`Box`](crate::Box), as stored in a ref.
#[derive(Clone)]
pub struct DomElement {
    dom: Weak<RefCell<Dom>>,
    id: NodeId,
}

impl PartialEq for DomElement {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && Weak::ptr_eq(&self.dom, &other.dom)
    }
}

impl std::fmt::Debug for DomElement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DomElement").field(&self.id).finish()
    }
}

/// Position and size of an element within the area the app renders to.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ElementMetrics {
    /// Distance from the left edge of the app's output, ignoring any content offset.
    pub x: i32,
    /// Distance from the top edge of the app's output, ignoring any content offset.
    pub y: i32,
    /// Width in columns.
    pub width: i32,
    /// Height in rows.
    pub height: i32,
    /// Width without the borders.
    pub client_width: i32,
    /// Height without the borders.
    pub client_height: i32,
}

/// Layout of an element relative to its parent. See [`use_box_metrics`](crate::use_box_metrics).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct BoxMetrics {
    /// Width in columns.
    pub width: i32,
    /// Height in rows.
    pub height: i32,
    /// Distance from the left edge of the parent.
    pub left: i32,
    /// Distance from the top edge of the parent.
    pub top: i32,
    /// Width without the borders.
    pub client_width: i32,
    /// Height without the borders.
    pub client_height: i32,
    /// Whether the element has been laid out. All other values are zero until then.
    pub has_measured: bool,
}

impl DomElement {
    pub(crate) fn new(dom: Weak<RefCell<Dom>>, id: NodeId) -> Self {
        Self { dom, id }
    }

    /// Size of the element, or zeros before the first layout and after it was removed.
    pub fn measure(&self) -> ElementMetrics {
        self.dom.upgrade().and_then(|dom| dom.borrow().measure(self.id)).unwrap_or_default()
    }

    pub(crate) fn box_metrics(&self) -> BoxMetrics {
        let Some(dom) = self.dom.upgrade() else { return BoxMetrics::default() };
        let dom = dom.borrow();
        let (Some(layout), Some(metrics)) = (dom.layout(self.id), dom.measure(self.id)) else {
            return BoxMetrics::default();
        };
        BoxMetrics {
            width: metrics.width,
            height: metrics.height,
            left: layout.left() as i32,
            top: layout.top() as i32,
            client_width: metrics.client_width,
            client_height: metrics.client_height,
            has_measured: true,
        }
    }
}

impl Dom {
    fn measure(&self, id: NodeId) -> Option<ElementMetrics> {
        let layout = self.layout(id)?;
        let (mut x, mut y) = (layout.left(), layout.top());
        let mut ancestor = self.node(id).parent;
        while let Some(id) = ancestor {
            if let Some(layout) = self.layout(id) {
                x += layout.left();
                y += layout.top();
            }
            ancestor = self.node(id).parent;
        }
        let (width, height) = (layout.width(), layout.height());
        let border = |edge| layout.border(edge);
        Some(ElementMetrics {
            x: x as i32,
            y: y as i32,
            width: width as i32,
            height: height as i32,
            client_width: (width - border(PhysicalEdge::Left) - border(PhysicalEdge::Right)) as i32,
            client_height: (height - border(PhysicalEdge::Top) - border(PhysicalEdge::Bottom)) as i32,
        })
    }
}

/// Measure a rendered element. Accepts what a ref holds, and returns zeros for `None`.
///
/// Layout runs after rendering, so call this from effects, input handlers or timers.
pub fn measure_element(element: impl Into<Option<DomElement>>) -> ElementMetrics {
    element.into().map(|element| element.measure()).unwrap_or_default()
}
