use std::rc::Rc;

use crate::input_events::start_recorder;
use crate::kitty_negotiation::kitty;
use crate::support::*;
use ink_tui::KittyMode;

const ENABLE: &str = "\x1b[>1u";
const DISABLE: &str = "\x1b[<u";

fn start_enabled(stdout: Rc<TestStdout>, stdin: Rc<TestStdin>) -> TestInstance {
    let options = RenderOptions { patch_console: false, ..kitty(KittyMode::Enabled) };
    testing::render_to(stdout, stdin, jsx! { <Text>"Hello"</Text> }, options)
}

#[test]
fn kitty_protocol_writes_enable_sequence_on_init_when_mode_is_enabled() {
    let app = start_enabled(TestStdout::new(100), TestStdin::new());
    assert!(app.stdout.writes().contains(&ENABLE.to_owned()));
}

#[test]
fn kitty_protocol_writes_disable_sequence_on_unmount() {
    let app = start_enabled(TestStdout::new(100), TestStdin::new());
    app.unmount();
    assert!(app.stdout.writes().contains(&DISABLE.to_owned()));
}

#[test]
fn kitty_protocol_not_enabled_when_stdin_is_not_a_tty() {
    let app = start_enabled(TestStdout::new(100), TestStdin::piped());
    assert!(!app.stdout.output().contains(ENABLE));
}

#[test]
fn kitty_protocol_not_enabled_when_stdout_is_not_a_tty() {
    let app = start_enabled(TestStdout::piped(100), TestStdin::new());
    assert!(!app.stdout.output().contains(ENABLE));
}

#[test]
fn kitty_protocol_auto_detection_does_not_enable_protocol_after_unmount() {
    let (app, _) = start_recorder(kitty(KittyMode::Auto), false);
    app.unmount();
    app.stdin.write("\x1b[?1u");
    wait(30);
    assert!(!app.stdout.output().contains(ENABLE));
}

/// The terminal can answer before anything listens.
#[test]
fn kitty_protocol_auto_detection_handles_synchronous_query_response() {
    let stdin = TestStdin::new();
    stdin.type_ahead("\x1b[?1u");
    let events: Rc<crate::input_events::Events> = Rc::default();
    let element = jsx! { <crate::input_events::Recorder events={events} label="a" /> };
    let options = RenderOptions { patch_console: false, ..kitty(KittyMode::Auto) };
    let app = testing::render_to(TestStdout::new(100), stdin, element, options);
    wait(30);
    assert!(app.stdout.output().contains(ENABLE));
    assert!(events.texts().is_empty());
}

fn detects(chunks: &[&str], is_enabled: bool, inputs: &[&str]) {
    let (app, events) = start_recorder(kitty(KittyMode::Auto), false);
    for chunk in chunks {
        app.stdin.write(chunk);
        wait(1);
    }
    wait(250);
    assert_eq!(app.stdout.output().contains(ENABLE), is_enabled);
    assert_eq!(events.texts(), inputs);
}

cases! { detects:
    fn kitty_protocol_auto_detection_handles_split_responses_with_surrounding_input(&["before\x1b[?", "0uafter"], true, &["before", "after"]);
    fn kitty_protocol_auto_detection_timeout_preserves_query_prefix_without_digits(&["\x1b[?"], false, &["[?"]);
    fn kitty_protocol_auto_detection_does_not_treat_query_response_without_digits_as_a_response(&["\x1b[?u"], false, &[]);
    fn kitty_protocol_auto_detection_does_not_treat_invalid_query_like_sequence_as_a_response(&["\x1b[?1x"], false, &[]);
}
