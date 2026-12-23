//! Port of Ink's `examples/table`.

use ink_tui::prelude::*;

const USERS: [(&str, &str); 10] = [
    ("Ada_Lovelace", "ada@example.com"),
    ("Grace.Hopper", "grace@example.com"),
    ("Alan42", "alan@example.com"),
    ("Margaret_Hamilton", "margaret@example.com"),
    ("Dennis.Ritchie", "dennis@example.com"),
    ("Barbara_Liskov", "barbara@example.com"),
    ("Ken.Thompson", "ken@example.com"),
    ("Katherine_Johnson", "katherine@example.com"),
    ("Edsger30", "edsger@example.com"),
    ("Radia.Perlman", "radia@example.com"),
];

#[component]
pub fn Table() -> Element {
    jsx! {
        <Box flexDirection="column" width="100%" maxWidth={80}>
            <Box>
                <Box width="10%">
                    <Text>"ID"</Text>
                </Box>

                <Box width="50%">
                    <Text>"Name"</Text>
                </Box>

                <Box width="40%">
                    <Text>"Email"</Text>
                </Box>
            </Box>

            for (id, (name, email)) in USERS.into_iter().enumerate() {
                <Box key={id}>
                    <Box width="10%">
                        <Text>{id}</Text>
                    </Box>

                    <Box width="50%">
                        <Text>{name}</Text>
                    </Box>

                    <Box width="40%">
                        <Text>{email}</Text>
                    </Box>
                </Box>
            }
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Table /> }).wait_until_exit()
}
