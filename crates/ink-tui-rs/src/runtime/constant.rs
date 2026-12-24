//! Elements that `jsx!` creates only once, because nothing in them ever changes.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};

use super::element::Element;

/// A place in the source code with such an element.
pub struct Constant(AtomicU32);

#[derive(Default)]
struct Constants {
    elements: RefCell<Vec<Element>>,
    was_used: Cell<bool>,
}

thread_local! {
    /// Elements belong to one thread, so each thread creates its own.
    static CONSTANTS: Constants = Constants::default();
}

/// Whether a constant was rendered since the last call. In React that is an update like any other, and
/// leads to a new frame.
pub(super) fn take_was_used() -> bool {
    CONSTANTS.try_with(|constants| constants.was_used.replace(false)).unwrap_or(false)
}

pub(super) fn set_was_used(was_used: bool) {
    let _ = CONSTANTS.try_with(|constants| constants.was_used.set(was_used));
}

impl Constant {
    /// Without an element yet.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    /// The position in the list of elements. The first thread to get here decides about it.
    fn index(&self) -> usize {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let id = match self.0.load(Ordering::Relaxed) {
            0 => {
                let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
                self.0.compare_exchange(0, id, Ordering::Relaxed, Ordering::Relaxed).err().unwrap_or(id)
            }
            id => id,
        };
        id as usize - 1
    }

    /// The element, which is only created the first time.
    pub fn get(&'static self, create: fn() -> Element) -> Element {
        let index = self.index();
        let known = CONSTANTS.try_with(|constants| {
            constants.was_used.set(true);
            constants.elements.borrow().get(index).filter(|element| !element.is_empty()).cloned()
        });
        if let Ok(Some(element)) = known {
            return element;
        }
        let element = create();
        // The thread may be ending, and then nothing can be kept anymore.
        let _ = CONSTANTS.try_with(|constants| {
            let mut elements = constants.elements.borrow_mut();
            if elements.len() <= index {
                elements.resize(index + 1, Element::EMPTY);
            }
            elements[index] = element.clone();
        });
        element
    }
}
