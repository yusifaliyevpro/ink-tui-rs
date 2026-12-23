use crate::support::*;

/// Mounting it again would show in its initial state.
#[component]
fn Stateful(initial_value: String) -> Element {
    let (value, _) = use_state(|| initial_value);
    jsx! { <Text>{value}</Text> }
}

fn preserves_child_state(before: Option<&'static str>, after: Option<&'static str>) {
    let app =
        start_concurrent(jsx! { <Box backgroundColor={before}><Stateful initialValue="original" /></Box> });
    assert!(app.last_frame().contains("original"));
    app.rerender(jsx! { <Box backgroundColor={after}><Stateful initialValue="reset" /></Box> });
    assert!(app.last_frame().contains("original"));
    assert!(!app.last_frame().contains("reset"));
}

cases! { preserves_child_state:
    fn box_preserves_child_state_when_adding_a_background_color(None, Some("red"));
    fn box_preserves_child_state_when_removing_a_background_color(Some("red"), None);
}
