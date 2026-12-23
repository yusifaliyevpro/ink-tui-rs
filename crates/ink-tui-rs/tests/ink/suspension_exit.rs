use crate::support::*;
use crate::suspend_terminal::Example;

fn stays_off_after_unmount(uses_callback: bool) {
    let slot = Slot::new();
    let instance = start_with(jsx! { <Example app={slot} /> }, RenderOptions::default());
    let unmount = || {
        instance.unmount();
        instance.wait_until_exit().unwrap();
    };
    if uses_callback {
        slot.get().suspend_terminal(unmount).unwrap();
    } else {
        let suspension = slot.get().suspend().unwrap();
        unmount();
        suspension.resume();
    }
    assert!(!instance.stdin.is_raw());
    assert!(!instance.stdin.is_listening());
}

cases! { stays_off_after_unmount:
    fn resuming_after_unmount_does_not_re_enable_terminal_input_callback_false(false);
    fn resuming_after_unmount_does_not_re_enable_terminal_input_callback_true(true);
}
