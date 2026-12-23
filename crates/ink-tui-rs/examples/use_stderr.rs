//! Port of Ink's `examples/use-stderr`.

use std::time::Duration;

use ink_tui::prelude::*;

#[component]
pub fn Example() -> Element {
    let stderr = use_stderr();

    use_effect(
        move || {
            let timer =
                set_interval(move || stderr.write("Hello from Ink to stderr\n"), Duration::from_secs(1));
            move || timer.clear()
        },
        (),
    );

    jsx! { <Text>"Hello World"</Text> }
}

fn main() -> Result {
    render(jsx! { <Example /> }).wait_until_exit()
}
