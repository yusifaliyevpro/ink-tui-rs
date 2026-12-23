use ink_tui::prelude::*;

#[component]
async fn Loading() -> Element {
    jsx! {}
}

#[component]
fn Nothing() {}

#[component]
fn Borrowed(name: &str) -> Element {
    jsx! { <Text>{name}</Text> }
}

#[component(memoized)]
fn Memoized() -> Element {
    jsx! {}
}

#[component]
fn Pattern((a, b): (i32, i32)) -> Element {
    jsx! { <Text>{a} {b}</Text> }
}

#[component]
fn Number() -> Element {
    1
}

fn main() {}
