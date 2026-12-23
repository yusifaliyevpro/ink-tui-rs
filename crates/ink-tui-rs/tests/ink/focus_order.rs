use crate::support::*;
use ink_tui::FocusManager;

#[component]
fn Field(id: String) -> Element {
    let focus = use_focus_with(FocusOptions { id: Some(id.clone()), ..FocusOptions::default() });
    jsx! { <Text>{id} ": " {if focus.is_focused { "focused" } else { "blurred" }}</Text> }
}

#[component]
fn Form(manager: Slot<FocusManager>, ids: Vec<&'static str>, has_unique_ids: bool) -> Element {
    manager.set(use_focus_manager());
    jsx! {
        <Box flexDirection="column">
            for (index, id) in ids.into_iter().enumerate() {
                <Field key={if has_unique_ids { id.to_owned() } else { format!("{id}-{index}") }} id={id} />
            }
        </Box>
    }
}

#[test]
fn focus_navigation_keeps_registration_order_after_keyed_reordering() {
    let manager = Slot::new();
    let app = start_concurrent(jsx! { <Form manager={manager} ids={vec!["a", "b", "c"]} hasUniqueIds /> });
    app.rerender(jsx! { <Form manager={manager} ids={vec!["c", "a", "b"]} hasUniqueIds /> });
    assert_eq!(app.last_frame(), "c: blurred\na: blurred\nb: blurred");
    app.stdin.write("\t");
    assert_eq!(manager.get().active_id.as_deref(), Some("a"));
}

/// The focused ids after each of several key presses.
fn press(app: &TestInstance, manager: &Slot<FocusManager>, key: &str, count: usize) -> Vec<String> {
    let press = |_| {
        app.stdin.write(key);
        manager.get().active_id.unwrap_or_default().to_string()
    };
    (0..count).map(press).collect()
}

#[test]
fn tab_visits_a_duplicated_focus_id_once_and_reaches_the_components_after_it() {
    let manager = Slot::new();
    let app = start_concurrent(jsx! { <Form manager={manager} ids={vec!["a", "x", "x", "b"]} /> });
    assert_eq!(press(&app, &manager, "\t", 5), ["a", "x", "b", "a", "x"]);
    assert_eq!(app.last_frame(), "a: blurred\nx: focused\nx: focused\nb: blurred");
    assert_eq!(press(&app, &manager, "\x1b[Z", 4), ["a", "b", "x", "a"]);
}

#[test]
fn tab_visits_a_non_adjacent_duplicated_focus_id_at_its_first_registration() {
    let manager = Slot::new();
    let app = start_concurrent(jsx! { <Form manager={manager} ids={vec!["x", "a", "x", "b"]} /> });
    assert_eq!(press(&app, &manager, "\t", 4), ["x", "a", "b", "x"]);
    assert_eq!(press(&app, &manager, "\x1b[Z", 4), ["b", "a", "x", "b"]);
}
