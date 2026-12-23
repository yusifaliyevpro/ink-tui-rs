//! Port of Ink's `examples/use-input`.

use ink_tui::prelude::*;

#[component]
pub fn Robot() -> Element {
    let app = use_app();
    let (x, set_x) = use_state(|| 1);
    let (y, set_y) = use_state(|| 1);

    use_input(move |input, key| {
        if input == "q" {
            app.exit();
        }

        if key.left_arrow {
            set_x.update(|x| (x - 1).max(1));
        }

        if key.right_arrow {
            set_x.update(|x| (x + 1).min(20));
        }

        if key.up_arrow {
            set_y.update(|y| (y - 1).max(1));
        }

        if key.down_arrow {
            set_y.update(|y| (y + 1).min(10));
        }
    });

    jsx! {
        <Box flexDirection="column">
            <Text>"Use arrow keys to move the face. Press “q” to exit."</Text>
            <Box height={12} paddingLeft={x} paddingTop={y}>
                <Text>"^_^"</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Robot /> }).wait_until_exit()
}
