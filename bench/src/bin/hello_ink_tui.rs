use ink_tui::prelude::*;

#[component]
fn Hello() -> Element {
    let (count, _) = use_state(|| 1);
    jsx! { <Box borderStyle="round"><Text color="green">"Hello " {count}</Text></Box> }
}

fn main() -> Result {
    render(jsx! { <Hello /> }).wait_until_exit()
}
