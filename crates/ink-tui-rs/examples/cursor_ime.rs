//! Port of Ink's `examples/cursor-ime`.

use ink_tui::ansi::{string_width, wrap_ansi};
use ink_tui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

const HEADING: &str = "Type Korean (Ctrl+C to exit):";
const PROMPT: &str = "> ";

#[component]
pub fn CursorIme() -> Element {
    let (text, set_text) = use_state(String::new);
    let cursor = use_cursor();
    let columns = use_window_size().columns;

    use_input(move |input, key| {
        if key.backspace || key.delete {
            set_text.update(|mut text| {
                if let Some((start, _)) = text.grapheme_indices(true).next_back() {
                    text.truncate(start);
                }
                text
            });
        } else if !input.is_empty() && !key.ctrl && !key.meta && !key.return_ {
            let input = input.to_owned();
            set_text.update(move |text| text + &input);
        }
    });

    // The space is the cursor's own cell, so that it goes to the next row at the terminal's edge.
    let wrapped = wrap_ansi(&format!("{HEADING}\n{PROMPT}{text} "), columns);
    let last_line = wrapped.lines().next_back().unwrap_or_default();
    // Wide characters (Korean, CJK, emoji) take two columns.
    cursor.set_cursor_position(CursorPosition {
        x: string_width(last_line) - 1,
        y: wrapped.lines().count() - 1,
    });

    jsx! {
        <Box flexDirection="column">
            <Text>{HEADING}</Text>
            <Text>{PROMPT} {text}</Text>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <CursorIme /> }).wait_until_exit()
}
