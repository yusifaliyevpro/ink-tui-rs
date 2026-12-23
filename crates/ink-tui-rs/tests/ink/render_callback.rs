use std::cell::RefCell;
use std::rc::Rc;

use crate::support::*;

fn observes_the_committed_frame(options: RenderOptions) {
    let stdout = TestStdout::new(100);
    let frames: Rc<RefCell<Vec<String>>> = Rc::default();
    let (output, observed) = (Rc::clone(&stdout), Rc::clone(&frames));
    let options = RenderOptions {
        on_render: Some(Rc::new(move |_| observed.borrow_mut().push(output.output()))),
        patch_console: false,
        ..options
    };
    let app = testing::render_to(stdout, TestStdin::new(), jsx! { <Text>"first"</Text> }, options);
    app.wait_until_render_flush();
    assert!(frames.borrow()[0].contains("first"));
    app.rerender(jsx! { <Text>"second"</Text> });
    app.wait_until_render_flush();
    assert!(frames.borrow().last().unwrap().contains("second"));
}

cases! { observes_the_committed_frame:
    fn on_render_observes_the_committed_frame_incremental_rendering_false(RenderOptions::default());
    fn on_render_observes_the_committed_frame_incremental_rendering_true(
        RenderOptions { incremental_rendering: true, ..RenderOptions::default() }
    );
    fn on_render_observes_the_committed_frame_debug_true(RenderOptions { debug: true, ..RenderOptions::default() });
    fn on_render_observes_the_committed_frame_is_screen_reader_enabled_true(
        RenderOptions { is_screen_reader_enabled: Some(true), ..RenderOptions::default() }
    );
}
