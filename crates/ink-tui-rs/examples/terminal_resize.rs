//! Port of Ink's `examples/terminal-resize`.

use ink_tui::prelude::*;

#[component]
pub fn TerminalResizeExample() -> Element {
    let WindowSize { columns, rows } = use_window_size();
    // Listening for input keeps the app running until Ctrl+C.
    use_input(|_, _| {});

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Text bold color="cyan">"Terminal Size"</Text>
            <Text>"Columns: " {columns}</Text>
            <Text>"Rows: " {rows}</Text>
            <Box marginTop={1}>
                <Text dimColor>"Resize your terminal to see the values update. Press Ctrl+C to exit."</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <TerminalResizeExample /> }).wait_until_exit()
}
