use crate::screen::Screen;
use crate::support::*;

#[component]
fn Hello(rerender: Slot<ink_tui::Dispatch<()>>) -> Element {
    let (_, dispatch) = use_reducer(|count: u32, ()| count + 1, || 0);
    rerender.set(dispatch);
    jsx! { <Text>"Hello"</Text> }
}

fn restores_unchanged_content(incremental_rendering: bool, screen_reader: bool, by_state: bool) {
    let rerender = Slot::new();
    let options = RenderOptions {
        incremental_rendering,
        is_screen_reader_enabled: Some(screen_reader),
        ..RenderOptions::default()
    };
    let app = start_with(jsx! { <Hello rerender={rerender} /> }, options);
    app.wait_until_render_flush();
    app.clear();
    if by_state {
        rerender.get().dispatch(())
    } else {
        app.rerender(jsx! { <Hello rerender={rerender} /> })
    }
    app.wait_until_render_flush();
    let mut screen = Screen::new(8);
    screen.write(&app.stdout.output());
    assert_eq!(screen.lines(), ["Hello"]);
}

cases! { restores_unchanged_content:
    fn rerender_restores_unchanged_content_after_clear_standard(false, false, false);
    fn state_update_restores_unchanged_content_after_clear_standard(false, false, true);
    fn rerender_restores_unchanged_content_after_clear_incremental(true, false, false);
    fn state_update_restores_unchanged_content_after_clear_incremental(true, false, true);
    fn rerender_restores_unchanged_content_after_clear_screen_reader(false, true, false);
    fn state_update_restores_unchanged_content_after_clear_screen_reader(false, true, true);
}
