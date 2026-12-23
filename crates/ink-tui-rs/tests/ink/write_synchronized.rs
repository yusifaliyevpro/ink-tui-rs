use std::rc::Rc;

use crate::internals::should_synchronize;
use crate::support::*;

/// The sequences around the first frame.
fn sync_sequences() -> (String, String) {
    let app = start_with(jsx! { <Text>"x"</Text> }, RenderOptions::default());
    let writes = app.stdout.writes();
    (writes[0].clone(), writes.last().unwrap().clone())
}

#[test]
fn bsu_is_the_expected_synchronized_update_sequence() {
    assert_eq!(sync_sequences().0, "\x1b[?2026h");
}

#[test]
fn esu_is_the_expected_synchronized_update_sequence() {
    assert_eq!(sync_sequences().1, "\x1b[?2026l");
}

/// Whether an app is interactive is always known by then. CI is checked when the app starts.
#[test]
fn should_synchronize_uses_ci_detection_when_interactive_is_not_specified() {
    let is_in_ci = ["CI", "CONTINUOUS_INTEGRATION"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| value != "0" && value != "false"));
    let stdout = TestStdout::new(100);
    let options = RenderOptions {
        stdout: Some(Rc::<TestStdout>::clone(&stdout)),
        stdin: Some(TestStdin::new()),
        patch_console: false,
        ..RenderOptions::default()
    };
    let _app = render_with(jsx! { <Text>"x"</Text> }, options);
    assert_eq!(stdout.output().contains("\x1b[?2026h"), !is_in_ci);
}

#[test]
fn should_synchronize_returns_false_for_non_tty_stream_when_interactive_is_not_specified() {
    let app = start_to(TestStdout::piped(80), jsx! { <Text>"x"</Text> }, RenderOptions::default());
    assert!(!app.stdout.output().contains("\x1b[?2026h"));
    assert!(!should_synchronize(&*TestStdout::piped(80), true));
}
