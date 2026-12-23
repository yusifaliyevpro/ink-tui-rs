//! Port of Ink's `examples/use-focus-with-id`.

use ink_tui::prelude::*;

#[component]
fn Item(id: String, label: String) -> Element {
    let is_focused = use_focus_with(FocusOptions { id: Some(id), ..FocusOptions::default() }).is_focused;
    jsx! {
        <Text>
            {label} " " if is_focused { <Text color="green">"(focused)"</Text> }
        </Text>
    }
}

#[component]
pub fn FocusExample() -> Element {
    let focus_manager = use_focus_manager();

    use_input(move |input, _| {
        if ["1", "2", "3"].contains(&input) {
            focus_manager.focus(input);
        }
    });

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Box marginBottom={1}>
                <Text>
                    "Press Tab to focus next element, Shift+Tab to focus previous element, Esc to reset focus."
                </Text>
            </Box>
            <Item id="1" label="Press 1 to focus" />
            <Item id="2" label="Press 2 to focus" />
            <Item id="3" label="Press 3 to focus" />
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <FocusExample /> }).wait_until_exit()
}
