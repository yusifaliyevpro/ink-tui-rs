use std::cell::Cell;
use std::rc::Rc;

use crate::support::*;

fn show(element: Element) -> String {
    render_plain(element, 80).unwrap()
}

fn still_works() {
    assert_eq!(show(jsx! { <Text>"Still works"</Text> }), "Still works");
}

#[test]
fn render_transform_component() {
    let element =
        jsx! { <Transform transform={|text, _| text.to_uppercase()}><Text>"hello"</Text></Transform> };
    assert_eq!(show(element), "HELLO");
}

#[component]
fn Updates(in_layout_effect: bool) -> Element {
    let (text, set_text) = use_state(|| "Initial");
    use_effect(
        move || {
            if !in_layout_effect {
                set_text.set("Updated")
            }
        },
        (),
    );
    use_layout_effect(
        move || {
            if in_layout_effect {
                set_text.set("Layout Updated")
            }
        },
        (),
    );
    jsx! { <Text>{text}</Text> }
}

#[test]
fn captures_initial_render_output_before_effect_driven_state_updates() {
    assert_eq!(show(jsx! { <Updates /> }), "Initial");
}

#[test]
fn use_layout_effect_state_updates_are_reflected_in_output() {
    assert_eq!(show(jsx! { <Updates inLayoutEffect /> }), "Layout Updated");
}

/// Counts how often effects ran and were cleaned up.
#[component]
fn Counts(counts: Rc<[Cell<u32>; 2]>, children: Children) -> Element {
    use_layout_effect(
        move || {
            counts[0].set(counts[0].get() + 1);
            let counts = Rc::clone(&counts);
            move || counts[1].set(counts[1].get() + 1)
        },
        (),
    );
    children
}

#[test]
fn runs_effect_cleanup_on_teardown() {
    let counts: Rc<[Cell<u32>; 2]> = Rc::default();
    assert_eq!(show(jsx! { <Counts counts={counts}><Text>"Cleanup test"</Text></Counts> }), "Cleanup test");
    assert_eq!([counts[0].get(), counts[1].get()], [1, 1]);
}

#[test]
fn runs_effect_cleanup_when_a_transform_throws() {
    let counts: Rc<[Cell<u32>; 2]> = Rc::default();
    let element = jsx! {
        <Counts counts={counts}>
            <Transform transform={|_, _| panic!("Transform failed")}><Text>"Hello"</Text></Transform>
        </Counts>
    };
    assert_eq!(render_plain(element, 80).unwrap_err().to_string(), "Transform failed");
    assert_eq!([counts[0].get(), counts[1].get()], [1, 1]);
    still_works();
}

#[component]
fn Broken(is_panic: bool) -> Result<Element> {
    if is_panic {
        std::panic::panic_any(());
    }
    Err(Error::new("Component error"))
}

#[test]
fn component_that_throws_propagates_the_error() {
    let error = render_plain(jsx! { <Broken /> }, 80).unwrap_err();
    assert_eq!(error.to_string(), "Component error");
}

/// A panic without a message is as close as it gets to throwing `undefined`.
#[test]
fn component_that_throws_undefined_does_not_silently_return_empty_output() {
    let error = render_plain(jsx! { <Broken isPanic /> }, 80).unwrap_err();
    assert_eq!(error.to_string(), "Unknown panic");
    still_works();
}

#[test]
fn subsequent_calls_work_after_a_component_error() {
    render_plain(jsx! { <Broken /> }, 80).unwrap_err();
    still_works();
}
