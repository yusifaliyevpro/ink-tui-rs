//! The tests of `use_stdout` and `use_stderr` are in `tests/terminal`.

use crate::input_events::start_recorder;
use crate::support::*;

#[component]
fn TwoInputs(received: Slot<String>) -> Element {
    let (input, set_input) = use_state(String::new);
    let handle = move |new: &str, _: Key| {
        let new = new.to_owned();
        set_input.update(move |input| input + &new);
    };
    use_input(handle);
    use_input_with(handle, InputOptions { is_active: false });
    received.set(input.clone());
    jsx! { <Text>{input}</Text> }
}

#[test]
fn use_input_ignore_input_if_not_active() {
    let received = Slot::new();
    let app = start_with(jsx! { <TwoInputs received={received} /> }, RenderOptions::default());
    app.stdin.write("x");
    assert_eq!(received.get(), "x");
}

fn receives_ctrl_c(input: &str) {
    let options = RenderOptions { exit_on_ctrl_c: false, ..RenderOptions::default() };
    let (app, events) = start_recorder(options, false);
    app.stdin.write(input);
    let events = events.inputs.borrow();
    assert!(matches!(&events[..], [(text, key)] if text == "c" && key.ctrl), "{events:?}");
}

cases! { receives_ctrl_c:
    fn use_input_handle_ctrl_c_when_exit_on_ctrl_c_is_false("\x03");
    fn use_input_handle_ctrl_c_via_kitty_protocol_when_exit_on_ctrl_c_is_false("\x1b[99;5u");
}

#[component]
fn Counter(count: Slot<usize>) -> Element {
    use_input(move |_, _| count.set(count.try_get().unwrap_or(0) + 1));
    Element::EMPTY
}

/// Node warns about too many listeners. What matters here is that all of them work.
#[test]
fn use_input_no_max_listeners_exceeded_warning_with_many_use_input_hooks() {
    let count = Slot::new();
    let app = start_with(
        jsx! { <>for index in 0..11 { <Counter key={index} count={count} /> }<Text>"ready"</Text></> },
        RenderOptions::default(),
    );
    app.stdin.write("x");
    assert_eq!(count.get(), 11);
    assert!(app.stderr.writes().is_empty());
}
