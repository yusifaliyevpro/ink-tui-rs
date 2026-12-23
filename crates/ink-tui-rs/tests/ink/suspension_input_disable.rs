use std::cell::RefCell;
use std::rc::Rc;

use crate::support::*;
use ink_tui::App;

type Log = Rc<RefCell<Vec<String>>>;

#[component]
fn Hooks(app: Slot<App>, input: bool, paste: bool, log: Option<Log>) -> Element {
    app.set(use_app());
    use_input_with(
        move |input, _| {
            if let Some(log) = &log {
                log.borrow_mut().push(input.to_owned());
            }
        },
        InputOptions { is_active: input },
    );
    use_paste_with(|_| {}, PasteOptions { is_active: paste });
    jsx! {}
}

/// Changes the hooks while the terminal is suspended. Returns the app after it was resumed, with
/// only the output from then on.
fn change_while_suspended(before: (bool, bool), after: (bool, bool)) -> TestInstance {
    let slot = Slot::new();
    let hooks = |(input, paste): (bool, bool)| jsx! { <Hooks app={slot} input={input} paste={paste} /> };
    let instance = start_with(hooks(before), RenderOptions::default());
    let suspension = slot.get().suspend().unwrap();
    let changes = instance.stdin.raw_mode_changes().len();
    instance.stdout.clear();
    instance.rerender(hooks(after));
    settle();
    assert_eq!(instance.stdin.raw_mode_changes().len(), changes, "nothing changes while suspended");
    assert!(!instance.stdin.is_listening());
    assert!(!instance.stdout.output().contains("\x1b[?2004"));
    suspension.resume();
    settle();
    instance
}

#[test]
fn resuming_does_not_enable_raw_mode_for_a_disabled_input_hook() {
    let instance = change_while_suspended((true, false), (false, false));
    assert!(!instance.stdin.is_raw() && !instance.stdin.is_listening());
}

fn does_not_restore_disabled_paste(keeps_input: bool) {
    let instance = change_while_suspended((keeps_input, true), (keeps_input, false));
    assert!(!instance.stdout.output().contains("\x1b[?2004"));
    assert_eq!(instance.stdin.is_raw(), keeps_input);
    assert_eq!(instance.stdin.is_listening(), keeps_input);
}

cases! { does_not_restore_disabled_paste:
    fn resuming_does_not_restore_disabled_bracketed_paste_other_input_active_false(false);
    fn resuming_does_not_restore_disabled_bracketed_paste_other_input_active_true(true);
}

#[test]
fn resuming_enables_raw_mode_for_an_input_hook_activated_while_suspended() {
    let instance = change_while_suspended((false, false), (true, false));
    assert!(instance.stdin.is_raw() && instance.stdin.is_listening());
}

#[test]
fn an_input_hook_activated_while_suspended_does_not_take_input_until_resume() {
    let slot = Slot::new();
    let log = Log::default();
    let hooks = |is_active: bool| jsx! { <Hooks app={slot} input={is_active} log={log} /> };
    let instance = start_with(hooks(false), RenderOptions::default());
    let suspension = slot.get().suspend().unwrap();
    instance.rerender(hooks(true));
    instance.stdin.write("x");
    assert!(log.borrow().is_empty());
    suspension.resume();
    instance.stdin.write("y");
    assert_eq!(*log.borrow(), ["y"]);
}

#[test]
fn a_paste_hook_activated_while_suspended_does_not_enable_bracketed_paste_until_resume() {
    let instance = change_while_suspended((false, false), (false, true));
    assert_eq!(instance.stdout.output().matches("\x1b[?2004h").count(), 1);
    assert_eq!(instance.stdin.raw_mode_changes(), [true]);
    assert!(instance.stdin.is_listening());
}

#[component]
fn Input() -> Element {
    use_input(|_, _| {});
    jsx! {}
}

#[component]
fn SuspendsInEffect(is_suspended: bool, stdin: Rc<TestStdin>, log: Log) -> Element {
    let app = use_app();
    use_effect(
        move || {
            if is_suspended {
                app.suspend_terminal(|| log.borrow_mut().push(format!("raw: {}", stdin.is_raw()))).unwrap();
            }
        },
        is_suspended,
    );
    jsx! { if !is_suspended { <Input /> } }
}

#[test]
fn suspending_in_the_same_commit_that_disables_the_last_input_hook_disables_raw_mode_before_the_callback_runs()
 {
    let (stdin, log) = (TestStdin::new(), Log::default());
    let example = |is_suspended: bool| {
        jsx! { <SuspendsInEffect isSuspended={is_suspended} stdin={stdin} log={log} /> }
    };
    let options = RenderOptions { patch_console: false, ..RenderOptions::default() };
    let instance = testing::render_to(TestStdout::new(100), Rc::clone(&stdin), example(false), options);
    settle();
    instance.rerender(example(true));
    settle();
    assert_eq!(*log.borrow(), ["raw: false"]);
    assert_eq!(stdin.raw_mode_changes(), [true, false]);
    assert!(!stdin.is_listening());
}
