use crate::support::*;
use crate::suspend_terminal::Example;
use ink_tui::TerminalSuspension;

/// Resuming takes the handle, so an old one can't be used again at all.
fn cannot_resume_a_later_suspension(resume: fn(TerminalSuspension)) {
    let slot = Slot::new();
    let instance = start_with(jsx! { <Example app={slot} /> }, RenderOptions::default());
    resume(slot.get().suspend().unwrap());
    let second = slot.get().suspend().unwrap();
    settle();
    assert!(!instance.stdin.is_raw());
    second.resume();
    assert!(instance.stdin.is_raw());
}

cases! { cannot_resume_a_later_suspension:
    fn an_old_suspension_cannot_resume_a_later_suspension_dispose_first_false(TerminalSuspension::resume);
    fn an_old_suspension_cannot_resume_a_later_suspension_dispose_first_true(drop);
}
