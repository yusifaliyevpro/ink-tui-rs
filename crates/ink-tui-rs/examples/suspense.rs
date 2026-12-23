//! Port of Ink's `examples/suspense`.

use std::time::Duration;

use ink_tui::prelude::*;

#[component]
fn Example(message: Resource<&'static str>) -> Result<Element> {
    // Shows the fallback until the message is there.
    let message = message.read()?;
    Ok(jsx! { <Text>{message}</Text> })
}

#[component]
fn Fallback() -> Element {
    jsx! { <Text>"Loading..."</Text> }
}

async fn load() -> &'static str {
    sleep(Duration::from_millis(500)).await;
    "Hello World"
}

fn main() -> Result {
    let message = Resource::new(load());
    let app = jsx! {
        <Suspense fallback={<Fallback />}>
            <Example message={message} />
        </Suspense>
    };
    render(app).wait_until_exit()
}
