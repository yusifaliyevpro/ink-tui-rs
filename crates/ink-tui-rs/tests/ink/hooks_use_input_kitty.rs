use crate::hooks_use_input::receives;
use crate::support::*;
use ink_tui::KeyEventType::{Press, Release, Repeat};

cases! { receives:
    fn use_input_handle_kitty_special_key_modifiers_without_event_type(
        "\x1b[1;9A", "", |key| key.up_arrow && key.super_ && !key.meta && key.event_type == Some(Press)
    );
    fn use_input_handle_kitty_keypad_navigation(
        "\x1b[57420;5:2u", "", |key| key.down_arrow && key.ctrl && key.event_type == Some(Repeat)
    );
    fn use_input_handle_kitty_alternate_key_codes(
        "\x1b[97:65:113;6:2;65u", "A", |key| key.ctrl && key.shift && key.event_type == Some(Repeat)
    );
    fn use_input_handle_kitty_keypad_associated_text("\x1b[57399;129;48u", "0", |key| key.num_lock);
    fn use_input_handle_kitty_keypad_enter("\x1b[57414u", "\r", |key| key.return_);
    fn use_input_kitty_associated_text_with_omitted_modifiers(
        "\x1b[0;;229u", "å", |key| key.event_type == Some(Press) && !key.ctrl && !key.meta && !key.shift
    );
    fn use_input_handle_kitty_protocol_super_modifier("\x1b[115;9u", "s", |key| key.super_);
    fn use_input_handle_kitty_protocol_hyper_modifier("\x1b[104;17u", "h", |key| key.hyper);
    fn use_input_handle_kitty_protocol_caps_lock("\x1b[97;65u", "a", |key| key.caps_lock);
    fn use_input_handle_kitty_protocol_num_lock("\x1b[97;129u", "a", |key| key.num_lock);
    fn use_input_kitty_caps_lock_text_does_not_imply_shift("\x1b[97;65;65u", "A", |key| key.caps_lock && !key.shift);
    fn use_input_handle_kitty_protocol_super_ctrl("\x1b[115;13u", "s", |key| key.super_ && key.ctrl);
    fn use_input_handle_kitty_protocol_press_event("\x1b[97;1:1u", "a", |key| key.event_type == Some(Press));
    fn use_input_handle_kitty_protocol_repeat_event("\x1b[97;1:2u", "a", |key| key.event_type == Some(Repeat));
    fn use_input_handle_kitty_protocol_release_event("\x1b[97;1:3u", "a", |key| key.event_type == Some(Release));
    fn use_input_handle_kitty_protocol_escape_key("\x1b[27u", "", |key| key.escape);
    fn use_input_handle_kitty_protocol_backspace_codepoint_127("\x1b[127u", "", |key| key.backspace);
    fn use_input_handle_kitty_protocol_delete("\x1b[3;1:1~", "", |key| key.delete);
    fn use_input_non_printable_kitty_key_capslock_produces_empty_input("\x1b[57358u", "", |_| true);
    fn use_input_non_printable_kitty_key_f13_produces_empty_input("\x1b[57376u", "", |_| true);
    fn use_input_non_printable_kitty_key_printscreen_produces_empty_input("\x1b[57361u", "", |_| true);
    fn use_input_kitty_protocol_space_key_produces_space_input("\x1b[32u", " ", |_| true);
    fn use_input_kitty_protocol_return_key_produces_carriage_return_input("\x1b[13u", "\r", |_| true);
    fn use_input_kitty_protocol_ctrl_letter_produces_input("\x1b[97;5u", "a", |key| key.ctrl);
}
