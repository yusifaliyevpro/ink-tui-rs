//! Port of Ink's `examples/use-transition`.

use std::thread;
use std::time::Duration;

use ink_tui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

fn delete_last_grapheme(mut text: String) -> String {
    if let Some((start, _)) = text.grapheme_indices(true).next_back() {
        text.truncate(start);
    }
    text
}

fn generate_items(filter: &str) -> Vec<String> {
    let fruits = ["Apple", "Banana", "Cherry", "Date", "Elderberry"];
    let items = (0..200).map(|index| format!("Item {}: {}", index + 1, fruits[index % 5]));
    if filter.is_empty() {
        return items.take(10).collect();
    }

    // Pretend that filtering is a lot of work.
    thread::sleep(Duration::from_millis(100));

    let filter = filter.to_lowercase();
    items.filter(|item| item.to_lowercase().contains(&filter)).take(10).collect()
}

#[component]
pub fn SearchApp() -> Element {
    let (query, set_query) = use_state(String::new);
    let (is_pending, transition) = use_transition();

    // Can lag behind.
    let (deferred_query, set_deferred_query) = use_state(String::new);

    let filter = deferred_query.clone();
    let filtered_items = use_memo(move || generate_items(&filter), deferred_query.clone());

    use_input(move |input, key| {
        if key.backspace || key.delete {
            set_query.update(delete_last_grapheme);
            transition.start(|| set_deferred_query.update(delete_last_grapheme));
        } else if !input.is_empty() && !key.ctrl && !key.meta && !key.return_ {
            let input = input.to_owned();
            let append = move |query: String| query + &input;
            set_query.update(append.clone());
            transition.start(|| set_deferred_query.update(append));
        }
    });

    jsx! {
        <Box flexDirection="column">
            <Text bold underline>"useTransition Demo"</Text>
            <Text dimColor>"(Type to search - input stays responsive while list updates)"</Text>
            <Box marginTop={1} />

            <Box>
                <Text>"Search: "</Text>
                <Text color="cyan">{if query.is_empty() { "(type something)" } else { &query }}</Text>
                if is_pending { <Text color="yellow">" (updating...)"</Text> }
            </Box>

            <Box marginTop={1} flexDirection="column">
                <Text bold>
                    "Results "
                    {if deferred_query.is_empty() {
                        "(showing first 10)".to_owned()
                    } else {
                        format!("for \"{deferred_query}\"")
                    }}
                    ":"
                </Text>
                if filtered_items.is_empty() {
                    <Text dimColor>" No items found"</Text>
                } else {
                    for item in filtered_items {
                        <Text key={&item} dimColor={is_pending}>{item}</Text>
                    }
                }
            </Box>

            <Box marginTop={1}>
                <Text dimColor>"Press Ctrl+C to exit"</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    // Transitions need concurrent mode.
    let options = RenderOptions { concurrent: true, ..RenderOptions::default() };
    render_with(jsx! { <SearchApp /> }, options).wait_until_exit()
}
