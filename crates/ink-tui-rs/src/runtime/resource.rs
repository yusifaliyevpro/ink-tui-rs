//! Data that components can wait for with a suspense boundary.

use std::cell::RefCell;
use std::fmt;
use std::future::Future;
use std::rc::Rc;

use crate::error::Result;
use crate::event_loop::{queue_microtask, spawn};

/// Something a suspended component waits for.
pub(crate) trait Suspender {
    /// Run `callback` once the wait is over, or soon if it already is.
    fn on_ready(&self, callback: Box<dyn FnOnce()>);
    fn is_ready(&self) -> bool;
}

/// The result of loading something, shared by every component that reads it.
///
/// The Rust counterpart of passing a promise to React's `use`. Create it outside of the component
/// that reads it, because a component that suspends before it was first shown loses its state.
///
/// ```no_run
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Message(message: Resource<String>) -> Result<Element> {
///     let message = message.read()?;
///     Ok(jsx! { <Text>{message}</Text> })
/// }
/// ```
pub struct Resource<T>(Rc<Shared<T>>);

struct Shared<T> {
    value: RefCell<Option<T>>,
    callbacks: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl<T> Clone for Resource<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for Resource<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: 'static> Resource<T> {
    /// Start loading right away.
    pub fn new(future: impl Future<Output = T> + 'static) -> Self {
        let resource = Self::pending();
        let shared = resource.clone();
        spawn(async move { shared.resolve(future.await) });
        resource
    }

    /// A resource that waits until [`Resource::resolve`] is called.
    pub fn pending() -> Self {
        Self(Rc::new(Shared { value: RefCell::new(None), callbacks: RefCell::default() }))
    }

    /// Provide the value and wake up everyone waiting for it. Only the first call counts.
    pub fn resolve(&self, value: T) {
        if self.is_ready() {
            return;
        }
        *self.0.value.borrow_mut() = Some(value);
        for callback in self.0.callbacks.take() {
            queue_microtask(callback);
        }
    }

    /// Whether the value has arrived.
    pub fn is_ready(&self) -> bool {
        self.0.value.borrow().is_some()
    }

    /// The value, or an error that suspends the component when passed on with `?`.
    pub fn read(&self) -> Result<T>
    where
        T: Clone,
    {
        match &*self.0.value.borrow() {
            Some(value) => Ok(value.clone()),
            None => Err(Suspended(self.0.clone()).into()),
        }
    }
}

impl<T: 'static> Suspender for Shared<T> {
    fn on_ready(&self, callback: Box<dyn FnOnce()>) {
        if self.is_ready() {
            queue_microtask(callback);
        } else {
            self.callbacks.borrow_mut().push(callback);
        }
    }

    fn is_ready(&self) -> bool {
        self.value.borrow().is_some()
    }
}

/// Signals that a component can't render yet.
pub(crate) struct Suspended(pub Rc<dyn Suspender>);

impl fmt::Debug for Suspended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Suspended")
    }
}

impl fmt::Display for Suspended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a component suspended without a <Suspense> boundary around it")
    }
}

impl std::error::Error for Suspended {}
