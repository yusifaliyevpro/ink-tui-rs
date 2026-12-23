use crate::hooks_use_input::receives;
use crate::input_events::start_recorder;
use crate::support::*;

cases! { receives:
    fn use_input_handle_up_arrow("\x1b[A", "", |key| key.up_arrow && !key.meta);
    fn use_input_handle_down_arrow("\x1b[B", "", |key| key.down_arrow && !key.meta);
    fn use_input_handle_left_arrow("\x1b[D", "", |key| key.left_arrow && !key.meta);
    fn use_input_handle_right_arrow("\x1b[C", "", |key| key.right_arrow && !key.meta);
    fn use_input_handle_meta_up_arrow("\x1b\x1b[A", "", |key| key.up_arrow && key.meta);
    fn use_input_handle_meta_down_arrow("\x1b\x1b[B", "", |key| key.down_arrow && key.meta);
    fn use_input_handle_meta_left_arrow("\x1b\x1b[D", "", |key| key.left_arrow && key.meta);
    fn use_input_handle_meta_right_arrow("\x1b\x1b[C", "", |key| key.right_arrow && key.meta);
    fn use_input_handle_ctrl_up_arrow("\x1b[1;5A", "", |key| key.up_arrow && key.ctrl);
    fn use_input_handle_ss3_ctrl_up_arrow("\x1bO1;5A", "", |key| key.up_arrow && key.ctrl);
    fn use_input_handle_ctrl_down_arrow("\x1b[1;5B", "", |key| key.down_arrow && key.ctrl);
    fn use_input_handle_ctrl_left_arrow("\x1b[1;5D", "", |key| key.left_arrow && key.ctrl);
    fn use_input_handle_ctrl_right_arrow("\x1b[1;5C", "", |key| key.right_arrow && key.ctrl);
    fn use_input_handle_page_down("\x1b[6~", "", |key| key.page_down && !key.meta);
    fn use_input_handle_page_up("\x1b[5~", "", |key| key.page_up && !key.meta);
    fn use_input_handle_home("\x1b[H", "", |key| key.home && !key.meta);
    fn use_input_handle_end("\x1b[F", "", |key| key.end && !key.meta);
}

#[test]
fn use_input_handles_rapid_arrows_and_enter_in_one_chunk() {
    let (app, events) = start_recorder(RenderOptions::default(), false);
    app.stdin.write("\x1b[B\x1b[B\x1b[B\r");
    let keys: Vec<(bool, bool)> =
        events.inputs.borrow().iter().map(|(_, key)| (key.down_arrow, key.return_)).collect();
    assert_eq!(keys, [(true, false), (true, false), (true, false), (false, true)]);
}
