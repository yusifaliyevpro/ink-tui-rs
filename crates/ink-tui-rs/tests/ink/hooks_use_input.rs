//! Ink runs these in a pseudo terminal with a program that exits on the right key. Here the input goes
//! straight to the app. `tests/terminal.rs` checks that input gets through a real terminal.

use std::rc::Rc;

use crate::input_events::{Events, start_recorder};
use crate::support::*;

/// Everything `use_input` passes on for some input, after giving incomplete sequences up.
fn inputs(input: &str) -> Rc<Events> {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.stdin.write(input);
    wait(50);
    events
}

/// Check that some input leads to exactly one event.
#[track_caller]
pub fn receives(input: &str, expected: &str, is_expected: fn(Key) -> bool) {
    let events = inputs(input);
    let events = events.inputs.borrow();
    let [(text, key)] = &events[..] else { panic!("expected one event, got {events:?}") };
    assert_eq!(text, expected);
    assert!(is_expected(*key), "{key:?}");
}

cases! { receives:
    fn use_input_handle_legacy_ctrl_space("\0", " ", |key| key.ctrl && !key.meta);
    fn use_input_handle_ctrl_punctuation_shortcut("\x1f", "_", |key| key.ctrl && !key.meta);
    fn use_input_handle_lowercase_character("q", "q", |key| !key.shift);
    fn use_input_handle_uppercase_character("Q", "Q", |key| key.shift);
    fn use_input_r_should_not_count_as_an_uppercase_character("\r", "\r", |key| !key.shift && key.return_);
    fn use_input_pasted_carriage_return("\rtest", "\rtest", |key| !key.return_);
    fn use_input_pasted_tab("\ttest", "\ttest", |key| !key.tab);
    fn use_input_receives_bracketed_paste_when_no_use_paste_handler_is_active("\x1b[200~hello\x1b[201~", "hello", |_| true);
    fn use_input_handle_escape("\x1b", "", |key| key.escape);
    fn use_input_escape_does_not_set_meta("\x1b", "", |key| key.escape && !key.meta);
    fn use_input_handle_ctrl("\x06", "f", |key| key.ctrl);
    fn use_input_handle_meta("\x1bm", "m", |key| key.meta);
    fn use_input_handle_ctrl_meta_letter("\x1b\x02", "b", |key| key.ctrl && key.meta);
    fn use_input_handle_meta_backspace_0x7_f("\x1b\x7f", "", |key| key.meta && key.backspace);
    fn use_input_flushes_esc_prefix_as_literal_input("\x1b[", "[", |key| !key.meta);
    fn use_input_handle_meta_o_with_pending_flush("\x1bO", "O", |key| key.meta);
    fn use_input_handle_tab("\t", "", |key| key.tab && !key.ctrl);
    fn use_input_handle_meta_tab("\x1b\t", "", |key| key.tab && key.meta && !key.ctrl);
    fn use_input_handle_shift_tab("\x1b[Z", "", |key| key.tab && key.shift);
    fn use_input_handle_backspace("\x08", "", |key| key.backspace);
    fn use_input_handle_delete("\x1b[3~", "", |key| key.delete);
    fn use_input_handle_remove_delete("\x1b[3~", "", |key| key.delete);
    fn use_input_handle_option_return_mac_os("\x1b\r", "\r", |key| key.return_ && key.meta);
    fn use_input_handle_ctrl_f1_without_crashing("\x1b[1;5P", "", |key| key.ctrl);
    fn use_input_handle_unmapped_ctrl_escape_sequence_without_crashing("\x1b[1;5Iq", "q", |key| !key.ctrl);
}

fn drops(sequence: &str) {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.stdin.write(sequence);
    app.stdin.write("q");
    let events = events.inputs.borrow();
    let [(text, key)] = &events[..] else { panic!("expected one event, got {events:?}") };
    assert_eq!(text, "q");
    assert!(!key.escape);
}

cases! { drops:
    fn use_input_drops_unmapped_control_sequence_focus_in("\x1b[I");
    fn use_input_drops_unmapped_control_sequence_focus_out("\x1b[O");
    fn use_input_drops_unmapped_control_sequence_cursor_position_report("\x1b[24;80R");
    fn use_input_drops_unmapped_control_sequence_sgr_mouse_report("\x1b[<0;10;20M");
    fn use_input_drops_unmapped_control_sequence_primary_device_attributes("\x1b[?62;1;4c");
    fn use_input_drops_unmapped_control_sequence_stray_bracketed_paste_end("\x1b[201~");
    fn use_input_drops_unmapped_control_sequence_unmapped_legacy_csi("\x1b[[Z");
    fn use_input_drops_unmapped_control_sequence_unmapped_modified_ss3("\x1bO1;5Z");
}

#[component]
fn Search(state: Slot<(String, String)>) -> Element {
    let (query, set_query) = use_state(|| "abcde".to_owned());
    let (deferred, set_deferred) = use_state(|| "abcde".to_owned());
    let (_, start) = use_transition();
    let shorten = |mut text: String| {
        text.pop();
        text
    };
    use_input(move |_, key| {
        if key.delete {
            set_query.update(shorten);
            start.start(|| set_deferred.update(shorten));
        }
    });
    state.set((query.clone(), deferred.clone()));
    jsx! { <Text>{query} " " {deferred}</Text> }
}

#[test]
fn use_input_discrete_priority_keeps_states_in_sync_with_use_transition_during_rapid_input() {
    let state = Slot::new();
    let options = RenderOptions { concurrent: true, ..RenderOptions::default() };
    let app = start_with(jsx! { <Search state={state} /> }, options);
    for _ in 0..5 {
        app.stdin.send("\x1b[3~");
        wait(30);
    }
    assert_eq!(state.get(), (String::new(), String::new()));
}
