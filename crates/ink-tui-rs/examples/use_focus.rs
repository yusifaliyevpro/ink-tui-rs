//! Port of Ink's `examples/use-focus`.

use ink_tui::prelude::*;

#[component]
fn Item(label: String) -> Element {
    let is_focused = use_focus().is_focused;
    jsx! {
        <Text>
            {label} " " if is_focused { <Text color="green">"(focused)"</Text> }
        </Text>
    }
}

#[component]
pub fn FocusExample() -> Element {
    jsx! {
        <Box flexDirection="column" padding={1}>
            <Box marginBottom={1}>
                <Text>
                    "Press Tab to focus next element, Shift+Tab to focus previous element, Esc to reset focus."
                </Text>
            </Box>
            <Item label="First" />
            <Item label="Second" />
            <Item label="Third" />
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <FocusExample /> }).wait_until_exit()
}
