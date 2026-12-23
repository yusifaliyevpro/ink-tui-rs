//! Port of Ink's `examples/aria`.

use ink_tui::prelude::*;

#[component]
pub fn AriaExample() -> Element {
    let (checked, set_checked) = use_state(|| false);

    use_input(move |input, _| {
        if input == " " {
            set_checked.update(|checked| !checked);
        }
    });

    jsx! {
        <Box flexDirection="column">
            <Text>
                "Press spacebar to toggle the checkbox. This example is best experienced with a screen reader."
            </Text>
            <Box marginTop={1}>
                <Box aria-role="checkbox" aria-state={{checked: checked}}>
                    <Text>{if checked { "[x]" } else { "[ ]" }}</Text>
                </Box>
            </Box>
            <Box marginTop={1}>
                <Text aria-hidden>"This text is hidden from screen readers."</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <AriaExample /> }).wait_until_exit()
}
