use crate::support::*;
use ink_tui::FocusManager;

#[component]
fn Test(
    #[prop(default = true)] show_first: bool,
    disable_first: bool,
    disable_second: bool,
    disable_third: bool,
    auto_focus: bool,
    disabled: bool,
    focus_next: bool,
    focus_previous: bool,
    unmount_children: bool,
) -> Element {
    let manager = use_focus_manager();
    let controls = manager.clone();
    use_effect(move || if disabled { controls.disable_focus() } else { controls.enable_focus() }, disabled);
    let controls = manager.clone();
    use_effect(
        move || {
            if focus_next {
                controls.focus_next();
            }
        },
        focus_next,
    );
    use_effect(
        move || {
            if focus_previous {
                manager.focus_previous();
            }
        },
        focus_previous,
    );
    if unmount_children {
        return jsx! {};
    }
    jsx! {
        <Box flexDirection="column">
            if show_first {
                <Item label="First" autoFocus={auto_focus} disabled={disable_first} />
            }
            <Item label="Second" autoFocus={auto_focus} disabled={disable_second} />
            <Item label="Third" autoFocus={auto_focus} disabled={disable_third} />
        </Box>
    }
}

#[component]
fn Item(label: String, auto_focus: bool, disabled: bool) -> Element {
    let focus = use_focus_with(FocusOptions { auto_focus, is_active: !disabled, id: None });
    jsx! { <Text>{label} " " {focus.is_focused.then_some("✔")}</Text> }
}

const NONE: &str = "First\nSecond\nThird";
const FIRST: &str = "First ✔\nSecond\nThird";
const SECOND: &str = "First\nSecond ✔\nThird";
const THIRD: &str = "First\nSecond\nThird ✔";
const TAB: &str = "\t";
const SHIFT_TAB: &str = "\x1b[Z";

/// Press keys and check what is focused after each.
#[track_caller]
fn check(app: &TestInstance, keys: &[(&str, &str)]) {
    for (key, expected) in keys {
        app.stdin.write(key);
        // A lone escape could be the start of something longer.
        wait(50);
        assert_eq!(app.last_frame(), *expected);
    }
}

fn kitty_navigation(input: &str, expected: &str) {
    let app = start_concurrent(jsx! { <Test autoFocus /> });
    assert_eq!(app.last_frame(), FIRST);
    check(&app, &[(input, expected)]);
}

cases! { kitty_navigation:
    fn focus_navigation_handles_kitty_tab("\x1b[9u", SECOND);
    fn focus_navigation_handles_kitty_shift_tab("\x1b[9;2u", THIRD);
    fn focus_navigation_handles_kitty_tab_repeat("\x1b[9;1:2u", SECOND);
    fn focus_navigation_handles_kitty_tab_release("\x1b[9;1:3u", FIRST);
    fn focus_navigation_handles_kitty_ctrl_tab("\x1b[9;5u", FIRST);
    fn focus_navigation_handles_kitty_alt_tab("\x1b[9;3u", FIRST);
    fn focus_navigation_handles_kitty_super_tab("\x1b[9;9u", FIRST);
    fn focus_navigation_handles_kitty_hyper_tab("\x1b[9;17u", FIRST);
    fn focus_navigation_handles_kitty_escape("\x1b[27u", NONE);
    fn focus_navigation_handles_kitty_escape_repeat("\x1b[27;1:2u", NONE);
    fn focus_navigation_handles_kitty_escape_release("\x1b[27;1:3u", FIRST);
    fn focus_navigation_handles_kitty_shift_escape("\x1b[27;2u", FIRST);
    fn focus_navigation_handles_kitty_ctrl_escape("\x1b[27;5u", FIRST);
    fn focus_navigation_handles_kitty_alt_escape("\x1b[27;3u", FIRST);
    fn focus_navigation_handles_kitty_super_escape("\x1b[27;9u", FIRST);
    fn focus_navigation_handles_kitty_hyper_escape("\x1b[27;17u", FIRST);
}

#[test]
fn do_not_focus_on_register_when_auto_focus_is_off() {
    assert_eq!(start(jsx! { <Test /> }).last_frame(), NONE);
}

#[test]
fn focus_the_first_component_to_register() {
    assert_eq!(start(jsx! { <Test autoFocus /> }).last_frame(), FIRST);
}

/// Ids are counted here instead of drawn at random, so they can't collide at all.
#[test]
fn generated_focus_ids_remain_distinct_when_random_values_collide() {
    let app = start_concurrent(jsx! { <Test autoFocus /> });
    assert_eq!(app.last_frame(), FIRST);
    check(&app, &[(TAB, SECOND), (TAB, THIRD)]);
}

#[test]
fn unfocus_active_component_on_esc() {
    let app = start(jsx! { <Test autoFocus /> });
    assert_eq!(app.last_frame(), FIRST);
    check(&app, &[("\x1b", NONE)]);
}

#[test]
fn switch_focus_to_first_component_on_tab() {
    check(&start(jsx! { <Test /> }), &[(TAB, FIRST)]);
}

#[test]
fn switch_focus_to_the_next_component_on_tab() {
    let app = start(jsx! { <Test /> });
    app.stdin.send(TAB);
    app.stdin.send(TAB);
    assert_eq!(app.last_frame(), SECOND);
}

#[test]
fn switch_focus_to_the_first_component_if_currently_focused_component_is_the_last_one_on_tab() {
    let app = start(jsx! { <Test autoFocus /> });
    app.stdin.send(TAB);
    app.stdin.send(TAB);
    assert_eq!(app.last_frame(), THIRD);
    check(&app, &[(TAB, FIRST)]);
}

#[test]
fn skip_disabled_component_on_tab() {
    check(&start(jsx! { <Test autoFocus disableSecond /> }), &[(TAB, THIRD)]);
}

#[test]
fn switch_focus_to_the_previous_component_on_shift_tab() {
    check(&start(jsx! { <Test autoFocus /> }), &[(TAB, SECOND), (SHIFT_TAB, FIRST)]);
}

#[test]
fn switch_focus_to_the_last_component_if_currently_focused_component_is_the_first_one_on_shift_tab() {
    check(&start(jsx! { <Test autoFocus /> }), &[(SHIFT_TAB, THIRD)]);
}

#[test]
fn skip_disabled_component_on_shift_tab() {
    let app = start(jsx! { <Test autoFocus disableSecond /> });
    app.stdin.send(SHIFT_TAB);
    app.stdin.send(SHIFT_TAB);
    assert_eq!(app.last_frame(), FIRST);
}

#[test]
fn reset_focus_when_focused_component_unregisters() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test autoFocus showFirst={false} /> });
    assert_eq!(app.last_frame(), "Second\nThird");
}

#[test]
fn focus_first_component_after_focused_component_unregisters() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test autoFocus showFirst={false} /> });
    assert_eq!(app.last_frame(), "Second\nThird");
    check(&app, &[(TAB, "Second ✔\nThird")]);
}

#[test]
fn toggle_focus_management() {
    let app = start(jsx! { <Test autoFocus /> });
    assert_eq!(app.last_frame(), FIRST);
    app.rerender(jsx! { <Test autoFocus disabled /> });
    assert_eq!(app.last_frame(), NONE);
    check(&app, &[(TAB, NONE)]);
    app.rerender(jsx! { <Test autoFocus /> });
    check(&app, &[(TAB, FIRST)]);
}

#[component]
fn Controller(manager: Slot<FocusManager>) -> Element {
    manager.set(use_focus_manager());
    jsx! {}
}

#[component]
fn ItemWithId(
    label: String,
    id: String,
    auto_focus: bool,
    #[prop(default = true)] is_active: bool,
) -> Element {
    let focus = use_focus_with(FocusOptions { id: Some(id), auto_focus, is_active });
    jsx! { <Text>{label} " " {focus.is_focused.then_some("✔")}</Text> }
}

#[test]
fn new_components_do_not_auto_focus_while_focus_management_is_disabled() {
    let manager = Slot::new();
    let app = start(jsx! { <Controller manager={manager} /> });
    manager.get().disable_focus();
    settle();
    app.rerender(jsx! {
        <>
            <Controller manager={manager} />
            <ItemWithId autoFocus id="new" label="New" />
        </>
    });
    assert_eq!(app.last_frame(), "New");
    manager.get().enable_focus();
    assert_eq!(app.last_frame(), "New");
    check(&app, &[(TAB, "New ✔")]);
}

#[test]
fn manually_focus_next_component() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test autoFocus focusNext /> });
    assert_eq!(app.last_frame(), SECOND);
}

#[test]
fn manually_focus_previous_component() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test autoFocus focusPrevious /> });
    assert_eq!(app.last_frame(), THIRD);
}

#[test]
fn does_not_crash_when_focusing_next_on_unmounted_children() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test focusNext unmountChildren /> });
    assert_eq!(app.last_frame(), "");
}

#[test]
fn does_not_crash_when_focusing_previous_on_unmounted_children() {
    let app = start(jsx! { <Test autoFocus /> });
    app.rerender(jsx! { <Test focusPrevious unmountChildren /> });
    assert_eq!(app.last_frame(), "");
}

#[test]
fn focuses_first_non_disabled_component() {
    assert_eq!(start(jsx! { <Test autoFocus disableFirst disableSecond /> }).last_frame(), THIRD);
}

#[test]
fn changing_auto_focus_does_not_reactivate_disabled_components() {
    let app = start(jsx! { <Test disableFirst /> });
    assert_eq!(app.last_frame(), NONE);
    app.rerender(jsx! { <Test autoFocus disableFirst /> });
    assert_eq!(app.last_frame(), SECOND);
    check(&app, &[(SHIFT_TAB, THIRD)]);
    app.rerender(jsx! { <Test disableFirst /> });
    check(&app, &[(TAB, SECOND)]);
}

#[test]
fn skips_disabled_elements_when_wrapping_around() {
    let app = start(jsx! { <Test autoFocus disableFirst /> });
    check(&app, &[(TAB, THIRD), (TAB, SECOND)]);
}

#[test]
fn skips_disabled_elements_when_wrapping_around_from_the_front() {
    check(&start(jsx! { <Test autoFocus disableThird /> }), &[(SHIFT_TAB, SECOND)]);
}

#[test]
fn focus_component_renders_in_concurrent_mode() {
    assert_eq!(start_concurrent(jsx! { <Test /> }).last_frame(), NONE);
}

#[test]
fn focus_component_with_auto_focus_renders_in_concurrent_mode() {
    assert_eq!(start_concurrent(jsx! { <Test autoFocus /> }).last_frame(), FIRST);
}

#[track_caller]
fn assert_active(manager: &Slot<FocusManager>, expected: Option<&str>) {
    settle();
    assert_eq!(manager.get().active_id.as_deref(), expected);
}

#[test]
fn active_id_from_use_focus_manager_reflects_currently_focused_component() {
    let manager = Slot::new();
    let app = start(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId label="First" id="first" />
            <ItemWithId label="Second" id="second" />
        </Box>
    });
    assert_active(&manager, None);
    app.stdin.write(TAB);
    assert_active(&manager, Some("first"));
    app.stdin.write(TAB);
    assert_active(&manager, Some("second"));
}

#[test]
fn active_id_resets_to_undefined_on_esc() {
    let manager = Slot::new();
    let app = start(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId label="First" id="first" />
        </Box>
    });
    app.stdin.write(TAB);
    assert_active(&manager, Some("first"));
    app.stdin.write("\x1b");
    wait(50);
    assert_active(&manager, None);
}

#[test]
fn active_id_is_set_immediately_when_component_uses_auto_focus() {
    let manager = Slot::new();
    let _app = start(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId autoFocus label="First" id="first" />
            <ItemWithId label="Second" id="second" />
        </Box>
    });
    assert_active(&manager, Some("first"));
}

#[test]
fn active_id_updates_when_focus_is_changed_programmatically() {
    let manager = Slot::new();
    let _app = start(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId label="First" id="first" />
            <ItemWithId label="Second" id="second" />
        </Box>
    });
    assert_active(&manager, None);
    manager.get().focus("second");
    assert_active(&manager, Some("second"));
    manager.get().focus("first");
    assert_active(&manager, Some("first"));
}

#[test]
fn programmatic_focus_skips_inactive_components_until_they_are_re_enabled() {
    let manager = Slot::new();
    let example = |is_active: bool| {
        jsx! {
            <Box flexDirection="column">
                <Controller manager={manager} />
                <ItemWithId autoFocus label="First" id="first" />
                <ItemWithId label="Second" id="second" isActive={is_active} />
            </Box>
        }
    };
    let app = start(example(false));
    assert_eq!(app.last_frame(), "First ✔\nSecond");
    manager.get().focus("second");
    assert_eq!(app.last_frame(), "First ✔\nSecond");
    app.rerender(example(true));
    settle();
    manager.get().focus("second");
    assert_eq!(app.last_frame(), "First\nSecond ✔");
}

#[test]
fn active_id_resets_to_undefined_when_focused_component_unmounts() {
    let manager = Slot::new();
    let app = start(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId key="first" autoFocus label="First" id="first" />
            <ItemWithId key="second" label="Second" id="second" />
        </Box>
    });
    assert_active(&manager, Some("first"));
    app.rerender(jsx! {
        <Box flexDirection="column">
            <Controller manager={manager} />
            <ItemWithId key="second" label="Second" id="second" />
        </Box>
    });
    assert_active(&manager, None);
}
