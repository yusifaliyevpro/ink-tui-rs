use crate::input_events::start_recorder;
use crate::support::*;

fn submits(sequence: &str) {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.stdin.write(sequence);
    let events = events.inputs.borrow();
    let [(input, key)] = &events[..] else { panic!("expected one event, got {events:?}") };
    assert_eq!(input, "\r");
    assert!(key.return_);
}

cases! { submits:
    fn normal_return_submits_through_use_input("\r");
    fn application_keypad_enter_submits_through_use_input("\x1bOM");
}
