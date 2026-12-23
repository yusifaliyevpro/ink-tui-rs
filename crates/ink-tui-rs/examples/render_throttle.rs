//! Port of Ink's `examples/render-throttle`.

use std::time::Duration;

use ink_tui::prelude::*;

#[component]
pub fn Counter() -> Element {
    let (count, set_count) = use_state(|| 0);

    use_effect(
        move || {
            let interval =
                set_interval(move || set_count.update(|count| count + 1), Duration::from_millis(10));
            move || interval.clear()
        },
        (),
    );

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Text>"Counter: " {count}</Text>
            <Text>"This updates every 10ms but renders are throttled"</Text>
            <Text>"Press Ctrl+C to exit"</Text>
        </Box>
    }
}

fn main() -> Result {
    // Only render every 100ms or so, instead of 30 times per second.
    let options = RenderOptions { max_fps: 10, ..RenderOptions::default() };
    render_with(jsx! { <Counter /> }, options).wait_until_exit()
}
