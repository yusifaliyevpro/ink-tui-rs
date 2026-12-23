//! Apps have an event loop of their own. Work on a Tokio runtime can still be awaited in it.

use std::time::Duration;

use ink_tui::prelude::*;
use ink_tui::testing;
use tokio::runtime::{Handle, Runtime};

#[component]
fn Loads(runtime: ink_tui::Shared<Handle>) -> Element {
    let (text, set_text) = use_state(|| "Loading...");
    use_effect(
        move || {
            let work = runtime.spawn(async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                "Hello from Tokio"
            });
            spawn(async move { set_text.set(work.await.unwrap()) });
        },
        (),
    );
    jsx! { <Text>{text}</Text> }
}

#[test]
fn awaits_work_on_a_tokio_runtime() {
    let runtime = Runtime::new().unwrap();
    let handle = ink_tui::Shared::new(runtime.handle().clone());
    let app = testing::render(jsx! { <Loads runtime={handle} /> });
    assert_eq!(app.last_frame(), "Loading...");
    app.wait_until_exit().unwrap();
    assert!(app.stdout.output().contains("Hello from Tokio"));
}
