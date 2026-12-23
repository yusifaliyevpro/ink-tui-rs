use crate::support::*;
use ink_tui::FocusManager;

#[component]
fn Field(id: String, auto_focus: bool) -> Element {
    let focus = use_focus_with(FocusOptions { id: Some(id.clone()), auto_focus, ..FocusOptions::default() });
    let name = if id.is_empty() { "empty".to_owned() } else { id };
    jsx! { <Text>{name} ": " {if focus.is_focused { "focused" } else { "blurred" }}</Text> }
}

#[component]
fn Form(manager: Slot<FocusManager>, children: Children) -> Element {
    manager.set(use_focus_manager());
    children
}

fn reports_focus(navigate: impl FnOnce(&TestInstance, FocusManager)) {
    let manager = Slot::new();
    let app = start_concurrent(jsx! { <Form manager={manager}><Field id="" /></Form> });
    assert_eq!(app.last_frame(), "empty: blurred");
    navigate(&app, manager.get());
    assert_eq!(app.last_frame(), "empty: focused");
    assert_eq!(manager.get().active_id.as_deref(), Some(""));
}

cases! { reports_focus:
    fn empty_focus_id_reports_focus_after_programmatic_navigation(|_, manager| manager.focus(""));
    fn empty_focus_id_reports_focus_after_tab_navigation(|app, _| app.stdin.write("\t"));
}

#[test]
fn autofocus_does_not_replace_an_already_focused_empty_id() {
    let manager = Slot::new();
    let app = start_concurrent(jsx! {
        <Form manager={manager}>
            <Box flexDirection="column">
                <Field autoFocus id="" />
                <Field autoFocus id="second" />
            </Box>
        </Form>
    });
    assert_eq!(app.last_frame(), "empty: focused\nsecond: blurred");
    assert_eq!(manager.get().active_id.as_deref(), Some(""));
}
