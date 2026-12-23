use crate::input_events::start_recorder;
use crate::support::*;
use crate::suspend_terminal::Example;
use ink_tui::__private::internals::resolve_flags;
use ink_tui::{KittyFlag, KittyKeyboardOptions, KittyMode};

pub fn kitty(mode: KittyMode) -> RenderOptions {
    let options = KittyKeyboardOptions { mode, ..KittyKeyboardOptions::default() };
    RenderOptions { kitty_keyboard: Some(options), ..RenderOptions::default() }
}

#[test]
fn associated_text_requests_include_all_key_reporting() {
    assert_eq!(resolve_flags(&[KittyFlag::ReportAssociatedText]), 24);
    assert_eq!(resolve_flags(&[KittyFlag::DisambiguateEscapeCodes, KittyFlag::ReportAssociatedText]), 25);
}

#[test]
fn auto_detection_consumes_responses_without_duplicating_input() {
    let (app, events) = start_recorder(kitty(KittyMode::Auto), false);
    app.stdin.write("x\x1b[?0u");
    wait(30);
    assert_eq!(events.texts(), ["x"]);
    assert!(app.stdout.output().contains("\x1b[>1u"));
}

fn suspendable(mode: KittyMode) -> (TestInstance, ink_tui::App) {
    let slot = Slot::new();
    let options = RenderOptions { alternate_screen: true, ..kitty(mode) };
    let app = start_with(jsx! { <Example app={slot} /> }, options);
    (app, slot.get())
}

#[test]
fn suspension_cancels_pending_keyboard_negotiation() {
    let (instance, app) = suspendable(KittyMode::Auto);
    let suspension = app.suspend().unwrap();
    instance.stdout.clear();
    instance.stdin.write("\x1b[?0u");
    wait(30);
    assert_eq!(instance.stdout.output(), "");
    suspension.resume();
    assert!(!instance.stdout.output().contains("\x1b[>1u"));
}

#[test]
fn unmount_while_suspended_does_not_pop_the_primary_keyboard_stack() {
    let (instance, app) = suspendable(KittyMode::Enabled);
    let suspension = app.suspend().unwrap();
    instance.unmount();
    suspension.resume();
    assert_eq!(instance.stdout.output().matches("\x1b[>1u").count(), 1);
    assert_eq!(instance.stdout.output().matches("\x1b[<u").count(), 1);
}

#[test]
fn pasted_query_responses_remain_input_and_do_not_enable_the_protocol() {
    let (app, events) = start_recorder(kitty(KittyMode::Auto), false);
    app.stdin.write("\x1b[200~\x1b[?0u\x1b[201~");
    wait(30);
    assert_eq!(events.texts(), ["[?0u"]);
    assert!(!app.stdout.output().contains("\x1b[>1u"));
}
