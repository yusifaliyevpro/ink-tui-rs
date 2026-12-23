//! The same screen as in `ink.mjs` and `ink_tui.rs`.

use std::hint::black_box;
use std::time::Instant;

use iocraft::prelude::*;

const ROWS: usize = 40;

#[derive(Default, Props)]
struct RowProps {
    index: usize,
    is_selected: bool,
}

#[component]
fn Row(props: &RowProps) -> impl Into<AnyElement<'static>> {
    let (index, is_selected) = (props.index, props.is_selected);
    let weight = if is_selected { Weight::Bold } else { Weight::Normal };
    element! {
        View(gap: 2) {
            Text(color: Color::Green, content: if is_selected { "❯" } else { " " })
            View(width: 28) { Text(weight, color: Color::White, content: format!("package-{index}")) }
            View(width: 14) { Text(color: Color::Red, content: format!("1.0.{index}")) }
            View(width: 14) { Text(color: Color::Green, content: format!("2.0.{index}")) }
        }
    }
}

#[derive(Default, Props)]
struct ScreenProps {
    selected: usize,
}

#[component]
fn Screen(props: &ScreenProps) -> impl Into<AnyElement<'static>> {
    let selected = props.selected;
    element! {
        View(flex_direction: FlexDirection::Column, border_style: BorderStyle::Round, border_color: Color::Grey, padding_left: 1, padding_right: 1) {
            #((0..ROWS).map(|index| element! { Row(key: index, index, is_selected: index == selected) }))
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("print") {
        println!("{}", element! { Screen(selected: 3usize) }.render(Some(100)));
        return;
    }
    let mut render = |index: usize| {
        let canvas = element! { Screen(selected: index % ROWS) }.render(Some(100));
        let mut output = Vec::new();
        canvas.write_ansi(&mut output).unwrap();
        black_box(output);
    };
    (0..400).for_each(&mut render);
    let start = Instant::now();
    (0..2000).for_each(&mut render);
    println!("render to string: {:.1} µs", start.elapsed().as_secs_f64() * 1e6 / 2000.0);
}
