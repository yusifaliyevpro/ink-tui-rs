use iocraft::prelude::*;

#[component]
fn Hello(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let count = hooks.use_state(|| 1);
    element! { View(border_style: BorderStyle::Round) { Text(color: Color::Green, content: format!("Hello {count}")) } }
}

fn main() {
    element!(Hello).print();
}
