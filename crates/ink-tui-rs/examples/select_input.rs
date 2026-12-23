//! Port of Ink's `examples/select-input`.

use ink_tui::prelude::*;

const ITEMS: [&str; 6] = ["Red", "Green", "Blue", "Yellow", "Magenta", "Cyan"];

#[component]
pub fn SelectInput() -> Element {
    let (selected_index, set_selected_index) = use_state(|| 0);
    let is_screen_reader_enabled = use_is_screen_reader_enabled();

    use_input(move |input, key| {
        if key.up_arrow {
            set_selected_index.update(|index| (index + ITEMS.len() - 1) % ITEMS.len());
        }

        if key.down_arrow {
            set_selected_index.update(|index| (index + 1) % ITEMS.len());
        }

        if is_screen_reader_enabled && let Ok(number @ 1..=ITEMS_LEN) = input.parse() {
            set_selected_index.set(number - 1);
        }
    });

    jsx! {
        <Box flexDirection="column" aria-role="list">
            <Text>"Select a color:"</Text>
            for (index, item) in ITEMS.into_iter().enumerate() {
                <Box
                    key={item}
                    aria-role="listitem"
                    aria-state={{selected: index == selected_index}}
                    aria-label={is_screen_reader_enabled.then(|| format!("{}. {item}", index + 1))}
                >
                    <Text color={(index == selected_index).then_some("blue")}>
                        {if index == selected_index { "> " } else { "  " }} {item}
                    </Text>
                </Box>
            }
        </Box>
    }
}

const ITEMS_LEN: usize = ITEMS.len();

fn main() -> Result {
    render(jsx! { <SelectInput /> }).wait_until_exit()
}
