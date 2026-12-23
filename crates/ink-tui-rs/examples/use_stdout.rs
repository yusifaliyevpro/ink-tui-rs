//! Port of Ink's `examples/use-stdout`.

use std::time::Duration;

use ink_tui::prelude::*;

#[component]
pub fn Example() -> Element {
    let stdout = use_stdout();
    let WindowSize { columns, rows } = use_window_size();

    use_effect(
        move || {
            let timer =
                set_interval(move || stdout.write("Hello from Ink to stdout\n"), Duration::from_secs(1));
            move || timer.clear()
        },
        (),
    );

    jsx! {
        <Box flexDirection="column" paddingX={2} paddingY={1}>
            <Text bold underline>"Terminal dimensions:"</Text>

            <Box marginTop={1}>
                <Text>"Width: " <Text bold>{columns}</Text></Text>
            </Box>
            <Box>
                <Text>"Height: " <Text bold>{rows}</Text></Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Example /> }).wait_until_exit()
}
