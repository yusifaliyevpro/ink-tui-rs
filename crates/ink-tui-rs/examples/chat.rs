//! Port of Ink's `examples/chat`.

use ink_tui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Default, PartialEq)]
struct Chat {
    input: String,
    messages: Vec<String>,
}

#[component]
pub fn ChatApp() -> Element {
    let (chat, set_chat) = use_state(Chat::default);

    use_input(move |character, key| {
        let character = character.to_owned();
        set_chat.update(move |mut chat| {
            if key.return_ {
                if !chat.input.is_empty() {
                    let input = std::mem::take(&mut chat.input);
                    chat.messages.push(format!("User: {input}"));
                }
            } else if key.backspace || key.delete {
                if let Some((start, _)) = chat.input.grapheme_indices(true).next_back() {
                    chat.input.truncate(start);
                }
            } else if !key.ctrl && !key.meta {
                chat.input.push_str(&character);
            }
            chat
        });
    });

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Box flexDirection="column">
                for (id, message) in chat.messages.iter().enumerate() {
                    <Text key={id}>{message}</Text>
                }
            </Box>

            <Box marginTop={1}>
                <Text>"Enter your message: " {chat.input}</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <ChatApp /> }).wait_until_exit()
}
