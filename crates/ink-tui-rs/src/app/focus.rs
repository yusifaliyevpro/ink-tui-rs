//! Port of the focus management in Ink's `App`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::input::keypress::Keypress;
use crate::runtime::{Context, SetState, create_context};

/// The focused component's id, for hooks that render depending on it.
pub(crate) static ACTIVE_FOCUS: Context<ActiveId> = create_context(|| None);

pub(crate) type ActiveId = Option<Rc<str>>;

struct Focusable {
    id: Rc<str>,
    is_active: bool,
}

/// Components that can be focused, in the order in which they appeared.
pub(crate) struct Focus {
    focusables: RefCell<Vec<Focusable>>,
    is_enabled: Cell<bool>,
    /// The id is state of the root component.
    pub set_active: Cell<Option<SetState<ActiveId>>>,
}

impl Default for Focus {
    fn default() -> Self {
        Self { focusables: RefCell::default(), is_enabled: Cell::new(true), set_active: Cell::default() }
    }
}

impl Focus {
    fn update(&self, update: impl Fn(ActiveId) -> ActiveId + 'static) {
        if let Some(set_active) = self.set_active.get() {
            set_active.update(update);
        }
    }

    fn set(&self, id: ActiveId) {
        if let Some(set_active) = self.set_active.get() {
            set_active.set(id);
        }
    }

    /// Remove the focus because of the escape key.
    pub fn blur(&self) {
        if self.is_enabled.get() {
            self.set(None);
        }
    }

    pub fn enable(&self) {
        self.is_enabled.set(true);
    }

    pub fn disable(&self) {
        self.is_enabled.set(false);
        self.set(None);
    }

    /// Focusable ids in order. Components that share an id count as one, at the first one's place.
    fn slots(&self) -> Vec<(Rc<str>, bool)> {
        let mut slots: Vec<(Rc<str>, bool)> = Vec::new();
        for focusable in self.focusables.borrow().iter() {
            if !slots.iter().any(|(id, _)| *id == focusable.id) {
                slots.push((Rc::clone(&focusable.id), focusable.is_active));
            }
        }
        slots
    }

    pub fn focus_next(&self) {
        let slots = self.slots();
        self.update(move |active| {
            let start = slots.iter().position(|(id, _)| Some(id) == active.as_ref()).map_or(0, |i| i + 1);
            let first_active =
                |slots: &[(Rc<str>, bool)]| slots.iter().find(|(_, a)| *a).map(|(id, _)| Rc::clone(id));
            first_active(&slots[start..]).or_else(|| first_active(&slots))
        });
    }

    pub fn focus_previous(&self) {
        let slots = self.slots();
        self.update(move |active| {
            let end = slots.iter().position(|(id, _)| Some(id) == active.as_ref()).unwrap_or(0);
            let last_active =
                |slots: &[(Rc<str>, bool)]| slots.iter().rfind(|(_, a)| *a).map(|(id, _)| Rc::clone(id));
            last_active(&slots[..end]).or_else(|| last_active(&slots))
        });
    }

    /// Focus a component by id. Does nothing if there is none that can be focused.
    pub fn focus(&self, id: &str) {
        if self.focusables.borrow().iter().any(|focusable| &*focusable.id == id && focusable.is_active) {
            self.set(Some(Rc::from(id)));
        }
    }

    pub fn add(&self, id: &Rc<str>, auto_focus: bool) {
        self.focusables.borrow_mut().push(Focusable { id: Rc::clone(id), is_active: true });
        if auto_focus && self.is_enabled.get() {
            let id = Rc::clone(id);
            self.update(move |active| active.or_else(|| Some(Rc::clone(&id))));
        }
    }

    pub fn remove(&self, id: &Rc<str>) {
        self.lose(id);
        self.focusables.borrow_mut().retain(|focusable| focusable.id != *id);
    }

    pub fn activate(&self, id: &Rc<str>) {
        self.set_is_active(id, true);
    }

    pub fn deactivate(&self, id: &Rc<str>) {
        self.lose(id);
        self.set_is_active(id, false);
    }

    fn lose(&self, id: &Rc<str>) {
        let id = Rc::clone(id);
        self.update(move |active| active.filter(|active| *active != id));
    }

    fn set_is_active(&self, id: &Rc<str>, is_active: bool) {
        for focusable in self.focusables.borrow_mut().iter_mut().filter(|focusable| focusable.id == *id) {
            focusable.is_active = is_active;
        }
    }

    /// Move the focus with Tab and Shift+Tab.
    pub fn on_key(&self, key: &Keypress) {
        if !self.is_enabled.get() || self.focusables.borrow().is_empty() {
            return;
        }
        if key.name != "tab" || key.is_release() || key.ctrl || key.meta || key.super_ || key.hyper {
            return;
        }
        if key.shift { self.focus_previous() } else { self.focus_next() }
    }
}
