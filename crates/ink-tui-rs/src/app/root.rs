//! The component around every app.

use std::rc::Rc;

use super::error_overview::ErrorOverview;
use super::focus::ACTIVE_FOCUS;
use super::ink::Ink;
use crate::components::ErrorBoundary;
use crate::error::Result;
use crate::runtime::{Component, Element, IntoElement, use_effect, use_state};

pub(super) struct AppRoot {
    pub ink: Rc<Ink>,
    pub children: Element,
}

impl Component for AppRoot {
    fn render(&self) -> Result<Element> {
        let (active_id, set_active) = use_state(|| None);
        self.ink.focus.set_active.set(Some(set_active));

        let ink = Rc::clone(&self.ink);
        use_effect(
            move || {
                let app = Rc::clone(&ink);
                let listener = ink.input.key_listeners.add(move |key| app.focus.on_key(key));
                move || {
                    ink.input.key_listeners.remove(listener);
                    ink.animations.stop();
                    ink.restore_terminal();
                }
            },
            (),
        );

        let ink = Rc::clone(&self.ink);
        let boundary = ErrorBoundary::new()
            .fallback(|error| Element::component(ErrorOverview { error }))
            .on_error(move |error| ink.exit(Err(error)))
            .child(&self.children);
        Ok(ACTIVE_FOCUS.provider(active_id, boundary).into_element())
    }
}
