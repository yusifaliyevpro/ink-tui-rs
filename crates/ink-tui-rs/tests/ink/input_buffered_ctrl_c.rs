use crate::input_events::start_recorder;
use crate::support::*;

fn exits(input: &str) {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.stdin.write(input);
    app.wait_until_exit().unwrap();
    assert!(!events.inputs.borrow().iter().any(|(_, key)| key.ctrl));
}

cases! { exits:
    fn ctrl_c_exits_when_buffered_with_text_u0003("\x03");
    fn ctrl_c_exits_when_buffered_with_text_u0003ab("\x03ab");
    fn ctrl_c_exits_when_buffered_with_text_ab_u0003("ab\x03");
}

#[test]
fn buffered_ctrl_c_respects_exit_on_ctrl_c_false() {
    let options = RenderOptions { exit_on_ctrl_c: false, ..RenderOptions::default() };
    let (app, events) = start_recorder(options, true);
    app.stdin.write("ab\x03cd");
    assert!(app.stdin.is_listening());
    assert_eq!(events.texts(), ["ab", "c", "cd"]);
    assert!(events.inputs.borrow()[1].1.ctrl);
    assert!(events.pastes.borrow().is_empty());
}

#[test]
fn buffered_ctrl_c_respects_bracketed_paste() {
    let (app, events) = start_recorder(RenderOptions::default(), true);
    app.stdin.write("\x1b[200~ab\x03cd\x1b[201~");
    assert!(app.stdin.is_listening());
    assert!(events.inputs.borrow().is_empty());
    assert_eq!(*events.pastes.borrow(), ["ab\x03cd"]);
}
