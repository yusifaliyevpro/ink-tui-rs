use ink_tui::prelude::*;

#[component]
fn Effect() -> Element {
    use_effect(|| 5, ());
    let (value, _) = use_state(|| std::io::Error::other("not comparable"));
    jsx! {}
}

fn main() {}
