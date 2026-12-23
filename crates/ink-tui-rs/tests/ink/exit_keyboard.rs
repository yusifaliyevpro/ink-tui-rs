use crate::input_events::start_recorder;
use crate::support::*;

fn handles(input: &str, exit_on_ctrl_c: bool, exits: bool) {
    let options = RenderOptions { exit_on_ctrl_c, concurrent: true, ..RenderOptions::default() };
    let (app, events) = start_recorder(options, false);
    app.stdin.write(input);
    assert_eq!(app.stdin.is_listening(), !exits);
    assert_eq!(events.inputs.borrow().is_empty(), exits);
    if exits {
        app.wait_until_exit().unwrap();
    }
}

cases! { handles:
    fn automatic_exit_handles_legacy_ctrl_c("\x03", true, true);
    fn automatic_exit_handles_legacy_ctrl_c_with_an_undefined_exit_option("\x03", RenderOptions::default().exit_on_ctrl_c, true);
    fn automatic_exit_handles_kitty_ctrl_c("\x1b[99;5u", true, true);
    fn automatic_exit_handles_kitty_ctrl_c_repeat("\x1b[99;5:2u", true, true);
    fn automatic_exit_handles_kitty_ctrl_c_release("\x1b[99;5:3u", true, false);
    fn automatic_exit_handles_kitty_ctrl_c_with_automatic_exit_disabled("\x1b[99;5u", false, false);
    fn automatic_exit_handles_kitty_c_without_ctrl("\x1b[99u", true, false);
}
