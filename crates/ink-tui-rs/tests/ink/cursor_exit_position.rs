use crate::screen::Screen;
use crate::support::*;

#[component]
fn Example() -> Element {
    use_cursor().set_cursor_position(CursorPosition { x: 2, y: 0 });
    jsx! { <Text>"Header\nFooter"</Text> }
}

fn output_after_unmount(incremental_rendering: bool, alternate_screen: bool) -> String {
    let options = RenderOptions { incremental_rendering, alternate_screen, ..RenderOptions::default() };
    let app = start_with(jsx! { <Example /> }, options);
    app.wait_until_render_flush();
    app.unmount();
    app.stdout.output()
}

fn returns_below_the_frame(is_incremental: bool) {
    let mut screen = Screen::new(10);
    screen.write(&output_after_unmount(is_incremental, false)).write("$ command");
    assert_eq!(screen.lines(), ["Header", "Footer", "$ command"]);
}

cases! { returns_below_the_frame:
    fn unmount_returns_a_positioned_cursor_below_the_frame_incremental_false(false);
    fn unmount_returns_a_positioned_cursor_below_the_frame_incremental_true(true);
}

fn does_not_move_the_primary_cursor(is_incremental: bool) {
    let output = output_after_unmount(is_incremental, true);
    let (_, restored) = output.split_once("\x1b[?1049l").unwrap();
    assert_eq!(restored, "\x1b[?25h");
}

cases! { does_not_move_the_primary_cursor:
    fn alternate_screen_exit_does_not_reposition_the_primary_cursor_incremental_false(false);
    fn alternate_screen_exit_does_not_reposition_the_primary_cursor_incremental_true(true);
}
