//! Port of Ink's `examples/counter`.

use std::time::Duration;

use ink_tui::prelude::*;

#[component]
pub fn Counter() -> Element {
    let (counter, set_counter) = use_state(|| 0);

    use_effect(
        move || {
            let timer =
                set_interval(move || set_counter.update(|counter| counter + 1), Duration::from_millis(100));
            move || timer.clear()
        },
        (),
    );

    jsx! { <Text color="green">{counter} " tests passed"</Text> }
}

fn main() -> Result {
    render(jsx! { <Counter /> }).wait_until_exit()
}
