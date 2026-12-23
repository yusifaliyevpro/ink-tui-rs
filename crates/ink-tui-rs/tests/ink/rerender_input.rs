use std::rc::Rc;

use crate::input_events::{Events, Recorder, start_recorder};
use crate::support::*;

/// Sends the input in two parts, and renders again in between.
fn send_around_rerender(first: &str, second: &str, pastes: bool) -> Rc<Events> {
    let (app, events) = start_recorder(RenderOptions::default(), pastes);
    app.stdin.send(first);
    app.rerender(jsx! { <Recorder events={events} label="b" pastes={pastes} /> });
    app.stdin.send(second);
    wait(20);
    events
}

#[test]
fn rerender_keeps_a_pending_escape_keypress() {
    let events = send_around_rerender("\x1b", "", false);
    let keys: Vec<bool> = events.inputs.borrow().iter().map(|(_, key)| key.escape).collect();
    assert_eq!(keys, [true]);
}

#[test]
fn rerender_keeps_an_escape_sequence_that_spans_two_reads() {
    let events = send_around_rerender("\x1b[", "A", false);
    let expected = Key { up_arrow: true, ..Key::default() };
    assert_eq!(*events.inputs.borrow(), [(String::new(), expected)]);
}

#[test]
fn rerender_keeps_a_bracketed_paste_that_spans_two_reads() {
    let events = send_around_rerender("\x1b[200~part1", "part2\x1b[201~", true);
    assert_eq!(*events.pastes.borrow(), ["part1part2"]);
    assert!(events.inputs.borrow().is_empty());
}

#[test]
fn rerender_does_not_detach_and_reattach_the_stdin_readable_listener() {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.rerender(jsx! { <Recorder events={events} label="b" /> });
    settle();
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    assert_eq!(app.stdin.listener_changes(), 1);
}
