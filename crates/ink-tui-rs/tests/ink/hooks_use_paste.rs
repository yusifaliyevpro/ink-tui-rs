use std::rc::Rc;

use crate::input_events::{Events, Recorder, start_recorder};
use crate::support::*;

fn receives_paste(paste: &str) {
    let (app, events) = start_recorder(RenderOptions::default(), true);
    app.stdin.write(&format!("\x1b[200~{paste}\x1b[201~"));
    assert_eq!(*events.pastes.borrow(), [paste]);
    assert!(events.inputs.borrow().is_empty());
    assert!(app.stdout.output().contains("\x1b[?2004h"));
    app.unmount();
    assert!(app.stdout.output().contains("\x1b[?2004l"));
}

cases! { receives_paste:
    fn use_paste_receives_bracketed_paste_as_single_text_blob("hello world");
    fn use_paste_paste_content_with_escape_sequences_is_delivered_verbatim("hello\x1b[Aworld");
    fn use_paste_use_input_does_not_receive_bracketed_paste_content("hello");
}

#[test]
fn use_paste_multiple_simultaneous_hooks_both_receive_the_same_paste_event() {
    let events: Rc<Events> = Rc::default();
    let app = start_with(
        jsx! { <><Recorder events={events} label="a" pastes /><Recorder events={events} label="b" pastes /></> },
        RenderOptions::default(),
    );
    app.stdin.write("\x1b[200~hello\x1b[201~");
    assert_eq!(*events.pastes.borrow(), ["hello", "hello"]);
}
