//! A component that notes everything it gets, for the tests about input.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::*;

#[derive(Default)]
pub struct Events {
    pub inputs: RefCell<Vec<(String, Key)>>,
    pub pastes: RefCell<Vec<String>>,
}

impl Events {
    pub fn texts(&self) -> Vec<String> {
        self.inputs.borrow().iter().map(|(input, _)| input.clone()).collect()
    }
}

#[component]
pub fn Recorder(events: Rc<Events>, label: String, pastes: bool) -> Element {
    let own_events = Rc::clone(&events);
    use_input(move |input, key| own_events.inputs.borrow_mut().push((input.to_owned(), key)));
    use_paste_with(
        move |text| events.pastes.borrow_mut().push(text.to_owned()),
        PasteOptions { is_active: pastes },
    );
    jsx! { <Text>{label}</Text> }
}

/// An app that records input, together with what it recorded.
pub fn start_recorder(options: RenderOptions, pastes: bool) -> (TestInstance, Rc<Events>) {
    let events = Rc::new(Events::default());
    let app = start_with(jsx! { <Recorder events={events} label="a" pastes={pastes} /> }, options);
    (app, events)
}
