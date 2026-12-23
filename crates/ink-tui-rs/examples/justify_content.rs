//! Port of Ink's `examples/justify-content`.

use ink_tui::prelude::*;

#[component]
pub fn JustifyContent() -> Element {
    jsx! {
        <Box flexDirection="column">
            for value in ["flex-start", "flex-end", "center", "space-around", "space-between", "space-evenly"] {
                <Box key={value}>
                    <Text>"["</Text>
                    <Box justifyContent={value} width={20} height={1}>
                        <Text>"X"</Text>
                        <Text>"Y"</Text>
                    </Box>
                    <Text>"] " {value}</Text>
                </Box>
            }
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <JustifyContent /> }).wait_until_exit()
}
