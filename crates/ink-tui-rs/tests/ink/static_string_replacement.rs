use std::cell::Cell;
use std::rc::Rc;

use crate::support::*;

/// Shows one static item, which an effect replaces or removes.
#[component]
fn Example(
    replaces: bool,
    #[prop(default = true)] has_live: bool,
    cleanups: Option<Rc<Cell<u32>>>,
) -> Element {
    let (is_updated, set_updated) = use_state(|| false);
    use_layout_effect(
        move || {
            set_updated.set(true);
            let cleanups = cleanups.clone();
            move || {
                if let Some(cleanups) = cleanups {
                    cleanups.set(cleanups.get() + 1);
                }
            }
        },
        (),
    );
    let item = if is_updated { "New" } else { "Old" };
    jsx! {
        <>
            if !is_updated || replaces {
                <Static key={item} items={[item]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            }
            if has_live { <Text>"Live"</Text> }
        </>
    }
}

fn reflects_a_layout_effect(replaces: bool, expected: &str) {
    assert_eq!(render_plain(jsx! { <Example replaces={replaces} /> }, 80).unwrap(), expected);
}

cases! { reflects_a_layout_effect:
    fn render_to_string_reflects_a_layout_effect_static_replacement(true, "New\nLive");
    fn render_to_string_reflects_a_layout_effect_static_removal(false, "Live");
}

#[component]
fn Appends() -> Element {
    let (items, set_items) = use_state(|| vec!["First"]);
    use_layout_effect(move || set_items.set(vec!["First", "Second"]), ());
    jsx! { <Static items={items}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static> }
}

#[test]
fn layout_effect_appends_to_the_same_static_retain_earlier_items() {
    assert_eq!(render_plain(jsx! { <Appends /> }, 80).unwrap(), "First\nSecond");
}

#[test]
fn replacement_static_survives_cleanup_in_static_only_output() {
    let cleanups = Rc::new(Cell::new(0));
    let element = jsx! { <Example replaces hasLive={false} cleanups={cleanups} /> };
    assert_eq!(render_plain(element, 80).unwrap(), "New");
    assert_eq!(cleanups.get(), 1);
}
