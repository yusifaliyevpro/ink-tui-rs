//! Storage behind the `Copy` handles that hooks return.
//!
//! A handle is an index into a thread-local arena plus a generation, so handles can be copied into
//! any number of closures. When the component that owns a value unmounts, its slot is released and
//! old handles to it stop working instead of reaching someone else's value.

use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RawHandle {
    index: u32,
    generation: u32,
}

struct Slot {
    generation: u32,
    value: Option<Rc<dyn Any>>,
}

#[derive(Default)]
struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

thread_local! {
    static HANDLES: RefCell<Arena> = RefCell::default();
}

pub(crate) fn insert(value: Rc<dyn Any>) -> RawHandle {
    HANDLES.with_borrow_mut(|arena| {
        if let Some(index) = arena.free.pop() {
            let slot = &mut arena.slots[index as usize];
            slot.value = Some(value);
            return RawHandle { index, generation: slot.generation };
        }
        arena.slots.push(Slot { generation: 0, value: Some(value) });
        RawHandle { index: arena.slots.len() as u32 - 1, generation: 0 }
    })
}

pub(crate) fn get(handle: RawHandle) -> Option<Rc<dyn Any>> {
    HANDLES.with_borrow(|arena| {
        let slot = arena.slots.get(handle.index as usize)?;
        (slot.generation == handle.generation).then(|| slot.value.clone()).flatten()
    })
}

pub(crate) fn remove(handle: RawHandle) {
    // The value is dropped after the arena is released, because dropping it may run user code.
    let _value = HANDLES.with_borrow_mut(|arena| {
        let slot = arena.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.generation = slot.generation.wrapping_add(1);
        arena.free.push(handle.index);
        slot.value.take()
    });
}

/// Number of values that are currently alive.
#[cfg(test)]
pub(crate) fn count() -> usize {
    HANDLES.with_borrow(|arena| arena.slots.len() - arena.free.len())
}

/// A typed handle. `Copy` no matter what it points to.
pub(crate) struct Handle<T: ?Sized> {
    pub raw: RawHandle,
    marker: PhantomData<fn() -> std::boxed::Box<T>>,
}

impl<T: ?Sized> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: ?Sized> Copy for Handle<T> {}

impl<T: ?Sized> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<T: ?Sized> Handle<T> {
    pub fn from_raw(raw: RawHandle) -> Self {
        Self { raw, marker: PhantomData }
    }
}

impl<T: 'static> Handle<T> {
    pub fn new(value: T) -> Self {
        Self::from_raw(insert(Rc::new(value)))
    }

    /// The value, unless its owner is gone.
    pub fn get(self) -> Option<Rc<T>> {
        get(self.raw)?.downcast().ok()
    }
}

/// Values of unmounted components stay readable for a while, because timers and tasks that outlive
/// the component may still check a ref to find out that they should stop.
const RETIRED: usize = 4096;

thread_local! {
    static RETIRED_HANDLES: RefCell<std::collections::VecDeque<RawHandle>> = RefCell::default();
}

/// Release a handle eventually, once enough other handles were retired after it.
pub(crate) fn retire(handle: RawHandle) {
    let expired = RETIRED_HANDLES.with_borrow_mut(|retired| {
        retired.push_back(handle);
        (retired.len() > RETIRED).then(|| retired.pop_front()).flatten()
    });
    if let Some(handle) = expired {
        remove(handle);
    }
}
