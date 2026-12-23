use ink_tui::prelude::*;

#[component]
fn Greeting(first_name: String, times: usize, loud: bool) -> Element {
    jsx! { <Text bold={loud}>{first_name.repeat(times)}</Text> }
}

#[component]
fn Button(on_press: Callback<fn(usize)>) -> Element {
    on_press.call(1);
    jsx! {}
}

fn main() {
    let _ = jsx! { <Greeting firstName="Ink" /> };
    let _ = jsx! { <Greeting firstName="Ink" times="two" /> };
    let _ = jsx! { <Greeting firstName="Ink" times={1} lod /> };
    let _ = jsx! { <Button onPress={|| {}} /> };
    let _ = jsx! { <Unknown /> };
}
