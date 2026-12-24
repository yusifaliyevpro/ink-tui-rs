//! What happens when a program or thread ends in the middle of something.

use std::future::pending;
use std::time::Duration;

use ink_tui::prelude::*;
use ink_tui::testing::render;

#[component]
fn Busy() -> Element {
    use_effect(
        || {
            spawn(async { sleep(Duration::from_secs(100)).await });
            let timer = set_interval(|| {}, Duration::from_secs(1));
            move || timer.clear()
        },
        (),
    );
    use_input(|_, _| {});
    jsx! { <Text>"Hello"</Text> }
}

/// Thread locals are dropped in any order, and a panic would end the whole process.
#[test]
fn threads_can_end_while_something_is_pending() {
    let end_with = |work: fn()| std::thread::spawn(work).join().unwrap();
    end_with(|| {
        spawn(pending());
    });
    end_with(|| {
        let _data = Resource::<String>::new(pending());
    });
    end_with(|| drop(render(jsx! { <Busy /> })));
    end_with(|| {
        let app = render(jsx! { <Busy /> });
        spawn(async move {
            let _app = app;
            pending::<()>().await;
        });
    });
    end_with(|| std::mem::forget(render(jsx! { <Busy /> })));
}
