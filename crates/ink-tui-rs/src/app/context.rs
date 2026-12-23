//! What hooks get to know about the app around them.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::dom::Dom;
use crate::runtime::{Context, create_context};

/// The tree that a component is rendered into.
#[derive(Clone)]
pub(crate) struct RootNode(Weak<RefCell<Dom>>);

impl RootNode {
    pub fn new(dom: &Rc<RefCell<Dom>>) -> Self {
        Self(Rc::downgrade(dom))
    }

    #[expect(dead_code, reason = "for use_box_metrics")]
    pub fn dom(&self) -> Option<Rc<RefCell<Dom>>> {
        self.0.upgrade()
    }
}

impl PartialEq for RootNode {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.0, &other.0)
    }
}

pub(crate) static ROOT: Context<Option<RootNode>> = create_context(|| None);
