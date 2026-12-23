use crate::support::*;
use ink_tui::FocusManager;

#[component]
fn Field(id: String) -> Element {
    let focus = use_focus_with(FocusOptions { id: Some(id.clone()), ..FocusOptions::default() });
    jsx! { <Text>{if focus.is_focused { format!("[{id}]") } else { id }}</Text> }
}

#[component]
fn Form(manager: Slot<FocusManager>) -> Element {
    manager.set(use_focus_manager());
    jsx! {
        <Box>
            <Field id="a" />
            <Field id="b" />
            <Field id="c" />
        </Box>
    }
}

fn preserves_call_order(concurrent: bool, is_strict: bool) {
    let slot = Slot::new();
    let form = jsx! { <Form manager={slot} /> };
    let element = if is_strict {
        jsx! { <StrictMode>{form}</StrictMode> }
    } else {
        form
    };
    let app = start_with(element, RenderOptions { debug: true, concurrent, ..RenderOptions::default() });
    let manager = slot.get();
    let active = || {
        settle();
        slot.get().active_id.map(|id| id.to_string())
    };

    manager.focus_next();
    manager.focus_next();
    assert_eq!(active().as_deref(), Some("b"), "two batched calls advance twice");
    manager.focus_next();
    manager.focus("a");
    assert_eq!(active().as_deref(), Some("a"), "an explicit focus after navigation wins");
    manager.focus("c");
    manager.focus_previous();
    assert_eq!(active().as_deref(), Some("b"), "navigation starts from the latest explicit focus");

    for expected in ["c", "a", "b", "c"] {
        app.stdin.write("\t");
        assert_eq!(active().as_deref(), Some(expected));
    }

    let moves: [fn(&FocusManager); 3] =
        [|manager| manager.focus_next(), |manager| manager.focus_previous(), |manager| manager.focus("a")];
    for move_focus in moves {
        manager.enable_focus();
        manager.focus("b");
        settle();
        move_focus(&manager);
        manager.disable_focus();
        assert_eq!(active(), None, "disabling takes effect after moving");
        assert_eq!(app.last_frame(), "abc");
        app.stdin.write("\t");
        assert_eq!(active(), None, "Tab stays disabled");
    }

    manager.enable_focus();
    app.stdin.write("\t");
    assert_eq!(active().as_deref(), Some("a"), "enabling focus brings back navigation");
    assert_eq!(app.last_frame(), "[a]bc");
}

cases! { preserves_call_order:
    fn focus_updates_preserve_call_order_concurrent_false_strict_mode_false(false, false);
    fn focus_updates_preserve_call_order_concurrent_false_strict_mode_true(false, true);
    fn focus_updates_preserve_call_order_concurrent_true_strict_mode_false(true, false);
    fn focus_updates_preserve_call_order_concurrent_true_strict_mode_true(true, true);
}
