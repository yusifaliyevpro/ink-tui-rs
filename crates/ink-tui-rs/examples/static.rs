//! Port of Ink's `examples/static`.

use std::time::Duration;

use ink_tui::prelude::*;

#[derive(Clone, PartialEq)]
struct Test {
    id: usize,
    title: String,
}

#[component]
pub fn Example() -> Element {
    let (tests, set_tests) = use_state(Vec::<Test>::new);

    use_effect(
        move || {
            spawn(async move {
                for id in 0..10 {
                    set_tests.update(move |mut tests| {
                        tests.push(Test { id, title: format!("Test #{}", id + 1) });
                        tests
                    });
                    sleep(Duration::from_millis(100)).await;
                }
            });
        },
        (),
    );

    let completed = tests.len();
    jsx! {
        <>
            <Static items={tests}>
                {|test: Test, _| jsx! {
                    <Box key={test.id}>
                        <Text color="green">"✔ " {test.title}</Text>
                    </Box>
                }}
            </Static>

            <Box marginTop={1}>
                <Text dimColor>"Completed tests: " {completed}</Text>
            </Box>
        </>
    }
}

fn main() -> Result {
    render(jsx! { <Example /> }).wait_until_exit()
}
