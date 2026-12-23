use crate::screen::Screen;
use crate::support::*;
use ink_tui::{App, Stdout};

const SHOW: &str = "\x1b[?25h";
const HIDE: &str = "\x1b[?25l";
const ENTER_ALTERNATE: &str = "\x1b[?1049h";
const EXIT_ALTERNATE: &str = "\x1b[?1049l";

/// Uses raw mode, and hands out what a component would use.
#[component]
pub fn Example(app: Slot<App>, stdout: Option<Slot<Stdout>>, children: Children) -> Element {
    app.set(use_app());
    if let Some(slot) = stdout {
        slot.set(use_stdout());
    }
    use_input(|_, _| {});
    if children.is_empty() {
        jsx! { <Text>"hello"</Text> }
    } else {
        children
    }
}

fn start_example(options: RenderOptions) -> (TestInstance, App) {
    let slot = Slot::new();
    let instance = start_with(jsx! { <Example app={slot} /> }, options);
    (instance, slot.get())
}

#[test]
fn suspend_terminal_hands_the_terminal_to_the_callback_then_restores_ink() {
    let (instance, app) = start_example(RenderOptions::default());
    assert!(instance.stdin.is_raw());
    instance.stdout.clear();
    let result = app.suspend_terminal(|| {
        assert!(!instance.stdin.is_raw());
        assert!(!instance.stdin.is_listening());
        assert!(instance.stdout.output().contains(SHOW));
        7
    });
    assert_eq!(result.unwrap(), 7);
    assert!(instance.stdin.is_raw() && instance.stdin.is_listening());
    let output = instance.stdout.output();
    assert!(output.rfind(HIDE) > output.rfind(SHOW));
    assert!(output.ends_with("hello\n\x1b[?2026l"));
}

#[test]
fn suspend_terminal_restores_the_terminal_even_if_the_callback_throws() {
    let (instance, app) = start_example(RenderOptions::default());
    let result = app.suspend_terminal(|| -> Result { Err(Error::new("boom")) });
    assert_eq!(result.unwrap().unwrap_err().to_string(), "boom");
    assert!(instance.stdin.is_raw());

    let panicking = std::panic::AssertUnwindSafe(|| app.suspend_terminal(|| panic!("boom")));
    assert!(std::panic::catch_unwind(|| panicking().map(|()| ())).is_err());
    assert!(instance.stdin.is_raw());
}

fn resumes(resume: impl FnOnce(ink_tui::TerminalSuspension)) {
    let (instance, app) = start_example(RenderOptions::default());
    let suspension = app.suspend().unwrap();
    assert!(!instance.stdin.is_raw());
    resume(suspension);
    assert!(instance.stdin.is_raw());
}

cases! { resumes:
    fn suspend_terminal_returns_a_disposable_that_resumes_on_resume(|suspension| suspension.resume());
    fn suspend_terminal_disposable_resumes_via_symbol_async_dispose(drop);
}

#[test]
fn suspend_terminal_keeps_ink_off_the_terminal_while_suspended() {
    let (app, stdout) = (Slot::new(), Slot::new());
    let instance = start_with(jsx! { <Example app={app} stdout={stdout} /> }, RenderOptions::default());
    let suspension = app.get().suspend().unwrap();
    instance.stdout.clear();
    stdout.get().write("output while suspended");
    wait(100);
    assert!(instance.stdout.writes().is_empty());
    suspension.resume();
}

#[test]
fn suspend_terminal_runs_the_callback_but_skips_the_handoff_when_not_interactive() {
    let options = RenderOptions { interactive: Some(false), ..RenderOptions::default() };
    let (instance, app) = start_example(options);
    assert_eq!(app.suspend_terminal(|| "ran").unwrap(), "ran");
    assert!(!instance.stdout.output().contains(SHOW));
}

#[test]
fn suspend_terminal_rejects_a_nested_suspend_while_already_suspended() {
    let (_instance, app) = start_example(RenderOptions::default());
    let nested = app.suspend_terminal(|| app.suspend_terminal(|| ()).unwrap_err()).unwrap();
    assert!(nested.to_string().contains("already suspended"));
}

#[test]
fn suspend_terminal_exits_and_re_enters_the_alternate_screen() {
    let (instance, app) = start_example(RenderOptions { alternate_screen: true, ..RenderOptions::default() });
    instance.stdout.clear();
    app.suspend_terminal(|| {
        assert!(instance.stdout.output().contains(EXIT_ALTERNATE));
        instance.stdout.clear();
    })
    .unwrap();
    assert!(instance.stdout.output().contains(ENTER_ALTERNATE));
}

fn shows_static_output_once(options: RenderOptions) {
    let slot = Slot::new();
    let element = jsx! {
        <Example app={slot}>
            <Static items={["S1", "S2", "S3"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Text>"live"</Text>
        </Example>
    };
    let stdout = TestStdout::new(100);
    stdout.set_size(Some(100), Some(5));
    let options = RenderOptions { alternate_screen: true, patch_console: false, ..options };
    let instance = testing::render_to(stdout, TestStdin::new(), element, options);
    settle();
    slot.get().suspend_terminal(|| ()).unwrap();
    wait(50);
    // The alternate screen is empty when it is entered again.
    let output = instance.stdout.output();
    let (_, resumed) = output.rsplit_once(ENTER_ALTERNATE).expect("the alternate screen was entered");
    let mut screen = Screen::new(5);
    screen.write(resumed);
    assert_eq!(screen.lines(), ["S1", "S2", "S3", "live"]);
}

cases! { shows_static_output_once:
    fn suspend_terminal_shows_static_output_once_after_resume_re_enters_the_alternate_screen_standard(RenderOptions::default());
    fn suspend_terminal_shows_static_output_once_after_resume_re_enters_the_alternate_screen_incremental(
        RenderOptions { incremental_rendering: true, ..RenderOptions::default() }
    );
    fn suspend_terminal_shows_static_output_once_after_resume_re_enters_the_alternate_screen_screen_reader(
        RenderOptions { is_screen_reader_enabled: Some(true), ..RenderOptions::default() }
    );
    fn suspend_terminal_shows_static_output_once_after_resume_re_enters_the_alternate_screen_debug(
        RenderOptions { debug: true, ..RenderOptions::default() }
    );
}

#[test]
fn suspend_terminal_rolls_back_so_a_later_suspend_works_if_handover_throws() {
    let (instance, app) = start_example(RenderOptions::default());
    instance.stdin.set_fails(true);
    assert!(app.suspend_terminal(|| ()).is_err());
    assert!(instance.stdin.is_listening());
    instance.stdin.set_fails(false);
    app.suspend_terminal(|| assert!(!instance.stdin.is_raw())).unwrap();
    assert!(instance.stdin.is_raw());
}
