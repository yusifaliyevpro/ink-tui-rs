use crate::support::*;
use crate::suspend_terminal::Example;

fn non_interactive() -> RenderOptions {
    RenderOptions { interactive: Some(false), ..RenderOptions::default() }
}

#[test]
fn non_interactive_suspension_keeps_the_latest_rendered_frame() {
    let slot = Slot::new();
    let example = |text: &str| jsx! { <Example app={slot}><Text>{text}</Text></Example> };
    let instance = start_with(example("before"), non_interactive());
    slot.get()
        .suspend_terminal(|| {
            instance.rerender(example("after"));
            instance.wait_until_render_flush();
        })
        .unwrap();
    instance.unmount();
    assert_eq!(instance.stdout.last_write(), "after\n");
}

#[component]
fn Writes(app: Slot<ink_tui::App>, stdout: Slot<ink_tui::Stdout>, stderr: Slot<ink_tui::Stderr>) -> Element {
    app.set(use_app());
    stdout.set(use_stdout());
    stderr.set(use_stderr());
    jsx! { <Text>"frame"</Text> }
}

fn preserves_writes(to_stderr: bool) {
    let (app, stdout, stderr) = (Slot::new(), Slot::new(), Slot::new());
    let element = jsx! { <Writes app={app} stdout={stdout} stderr={stderr} /> };
    let instance = start_with(element, non_interactive());
    app.get()
        .suspend_terminal(|| {
            if to_stderr {
                stderr.get().write("child result\n")
            } else {
                stdout.get().write("child result\n")
            }
        })
        .unwrap();
    let target = if to_stderr { &instance.stderr } else { &instance.stdout };
    assert!(target.writes().contains(&"child result\n".to_owned()));
}

cases! { preserves_writes:
    fn non_interactive_suspension_preserves_stdout_writes(false);
    fn non_interactive_suspension_preserves_stderr_writes(true);
}
