//! `jsx!` and `#[component]`: everything they accept, and what it turns into.

use std::cell::Cell;
use std::rc::Rc;

use ink_tui::prelude::*;
use ink_tui::testing::set_color_level;
use ink_tui::{Color, ColorLevel};

fn show(element: impl IntoElement) -> String {
    render_to_string(element, 40).unwrap()
}

#[test]
fn text_and_expressions_are_joined() {
    let name = "Ink";
    let count = 3;
    assert_eq!(show(jsx! { <Text>"Hello, " {name} "! " {count} 'x' {1.5}</Text> }), "Hello, Ink! 3x1.5");
}

#[test]
fn variables_can_be_used_again() {
    let name = String::from("Ink");
    let element = jsx! { <Text>{name} " " {name}</Text> };
    assert_eq!(show(element), "Ink Ink");
    assert_eq!(name, "Ink");
}

#[test]
fn props_accept_strings_values_and_flags() {
    set_color_level(ColorLevel::TrueColor);
    let is_bold = false;
    let element = jsx! { <Text color="green" bold={is_bold} underline>"x"</Text> };
    assert_eq!(show(element), "\x1b[4m\x1b[32mx\x1b[39m\x1b[24m");
    let color = Some("#ff8800");
    assert_eq!(show(jsx! { <Text color={color}>"x"</Text> }), "\x1b[38;2;255;136;0mx\x1b[39m");
    assert_eq!(show(jsx! { <Text color={Color::Red}>"x"</Text> }), "\x1b[31mx\x1b[39m");
    let is_ok = true;
    let element = jsx! { <Text color={if is_ok { "blue" } else { "red" }}>"x"</Text> };
    assert_eq!(show(element), "\x1b[34mx\x1b[39m");
}

#[test]
fn boxes_take_ink_style_props() {
    let element = jsx! {
        <Box flexDirection="column" width={12} borderStyle="round" paddingX={1}>
            <Text>"one"</Text>
            <Box justifyContent="flex-end" width="50%"><Text>"two"</Text></Box>
        </Box>
    };
    assert_eq!(show(element), "╭──────────╮\n│ one      │\n│  two     │\n╰──────────╯");
}

#[test]
fn borders_can_be_custom_objects() {
    let element = jsx! {
        <Box
            borderStyle={{
                topLeft: "1", top: "-", topRight: "2", right: "|",
                bottomRight: "3", bottom: "_", bottomLeft: "4", left: "!",
            }}
        >
            <Text>"x"</Text>
        </Box>
    };
    assert_eq!(show(jsx! { <Box width={3}>{element}</Box> }), "1-2\n!x|\n4_3");
}

#[test]
fn conditions_loops_and_matches_are_children() {
    let items: Vec<&str> = "a b c".split(' ').collect();
    let selected: Option<&str> = Some("b");
    let element = jsx! {
        <Box flexDirection="column">
            if items.len() > 5 {
                <Text>"many"</Text>
            } else if items.is_empty() {
                <Text>"none"</Text>
            } else {
                <Text>"some"</Text>
            }
            if let Some(selected) = selected {
                <Text>"selected " {selected}</Text>
            }
            for (index, item) in items.iter().enumerate() {
                let number = index + 1;
                <Text key={item}>{number} "." {item}</Text>
            }
            match items.len() {
                0 => "",
                1 | 2 => { <Text>"few"</Text> }
                n if n > 2 => <Text>{n} " items"</Text>,
                _ => {}
            }
            {items.is_empty()}
            {/* a comment */}
        </Box>
    };
    assert_eq!(show(element), "some\nselected b\n1.a\n2.b\n3.c\n3 items");
}

#[test]
fn fragments_group_children() {
    let element = jsx! {
        <>
            <Text>"a"</Text>
            <>
                <Text>"b"</Text>
                <Text>"c"</Text>
            </>
        </>
    };
    assert_eq!(show(jsx! { <Box flexDirection="column">{element}</Box> }), "a\nb\nc");
    assert_eq!(show(jsx! {}), "");
    assert_eq!(show(jsx! { <></> }), "");
}

#[test]
fn the_standard_box_stays_available() {
    let boxed: Box<dyn Fn() -> i32> = Box::new(|| 7);
    assert_eq!(show(jsx! { <Box marginLeft={2}><Text>{boxed()}</Text></Box> }), "  7");
}

#[component]
fn Greeting(
    name: String,
    #[prop(default = 1)] times: usize,
    excited: bool,
    mark: Option<String>,
    children: Children,
) -> Element {
    let mark = mark.unwrap_or_else(|| if excited { "!".into() } else { ".".into() });
    jsx! {
        <Box>
            <Text>{format!("Hello, {name}{mark}").repeat(times)}</Text>
            {children}
        </Box>
    }
}

#[test]
fn components_have_required_and_optional_props() {
    assert_eq!(show(jsx! { <Greeting name="Ink" /> }), "Hello, Ink.");
    assert_eq!(show(jsx! { <Greeting name="Ink" times={2} excited /> }), "Hello, Ink!Hello, Ink!");
    let name = String::from("you");
    let mark = Some("?");
    assert_eq!(show(jsx! { <Greeting name={name} mark={mark} /> }), "Hello, you?");
    assert_eq!(
        show(jsx! { <Greeting name={name} mark="…"><Text>" Bye"</Text></Greeting> }),
        "Hello, you… Bye"
    );
}

#[test]
fn builders_work_without_the_macro() {
    let greeting = Greeting::builder().name("Ink").excited(true).build();
    assert_eq!(show(Element::component(greeting)), "Hello, Ink!");
    let element = ink_tui::Box::new().padding_left(1).child(Text::new().bold(false).child("x"));
    assert_eq!(show(element), " x");
}

/// Shows that `borderColor` style names work for own components too.
#[component]
fn Panel(border_color: Color, on_change: Callback<fn(String, usize)>, fallback: Option<Element>) -> Element {
    use_effect(move || on_change.call("mounted".to_owned(), 2), ());
    jsx! { <Text color={border_color}>"panel"{fallback}</Text> }
}

#[test]
fn props_are_camel_case_and_callbacks_take_closures() {
    set_color_level(ColorLevel::TrueColor);
    let calls = Rc::new(Cell::new(0));
    let counter = Rc::clone(&calls);
    let element = jsx! {
        <Panel
            borderColor="red"
            onChange={move |text, n| counter.set(counter.get() + text.len() + n)}
            fallback={<Text>"!"</Text>}
        />
    };
    assert_eq!(show(element), "\x1b[31mpanel!\x1b[39m");
    assert_eq!(calls.get(), 9);
}

#[component]
fn Forwarding(on_change: Callback<fn(String, usize)>, on_done: Option<Callback<fn()>>) -> Element {
    use_effect(
        move || {
            if let Some(on_done) = on_done {
                on_done.call();
            }
        },
        (),
    );
    jsx! { <Panel borderColor="red" onChange={on_change} /> }
}

#[test]
fn callbacks_can_be_passed_on() {
    let calls = Rc::new(Cell::new(0));
    let (counter, done) = (Rc::clone(&calls), Rc::clone(&calls));
    show(jsx! {
        <Forwarding
            onChange={move |_, n| counter.set(counter.get() + n)}
            onDone={move || done.set(done.get() + 100)}
        />
    });
    assert_eq!(calls.get(), 102);
    let on_change = |_: String, _: usize| {};
    show(jsx! { <Forwarding onChange={on_change} /> });
}

#[component]
fn List<T: Clone + 'static>(items: Vec<T>, children: Rc<dyn Fn(T) -> Element>) -> Element {
    jsx! {
        <Box flexDirection="column">
            for item in items {
                {children(item)}
            }
        </Box>
    }
}

#[test]
fn components_can_be_generic() {
    let numbers = vec![1, 2];
    let row: Rc<dyn Fn(i32) -> Element> = Rc::new(|n| jsx! { <Text>{n * 10}</Text> });
    assert_eq!(show(jsx! { <List items={numbers} children={row} /> }), "10\n20");
}

#[component]
fn Parse(input: String) -> Result<Element> {
    let number: i32 = input.parse()?;
    if number < 0 {
        return Ok(jsx! { <Text>"negative"</Text> });
    }
    Ok(jsx! { <Text>{number + 1}</Text> })
}

#[test]
fn components_can_fail_and_return_early() {
    assert_eq!(show(jsx! { <Parse input="41" /> }), "42");
    assert_eq!(show(jsx! { <Parse input="-1" /> }), "negative");
    let error = render_to_string(jsx! { <Parse input="x" /> }, 40).unwrap_err();
    assert_eq!(error.to_string(), "invalid digit found in string");
    let element = jsx! {
        <ErrorBoundary fallback={|error| jsx! { <Text>"Oops: " {error.to_string()}</Text> }}>
            <Parse input="x" />
        </ErrorBoundary>
    };
    assert_eq!(show(element), "Oops: invalid digit found in string");
}

static THEME: Context<&str> = create_context(|| "light");

#[component(memo)]
fn Themed() -> Element {
    let theme = use_context(&THEME);
    jsx! { <Text>{theme}</Text> }
}

#[test]
fn contexts_are_tags() {
    let element = jsx! {
        <Box>
            <Themed />
            <THEME value="dark"><Text>"/"</Text><Themed /></THEME>
        </Box>
    };
    assert_eq!(show(element), "light/dark");
}

#[test]
fn static_items_come_first() {
    let logs = vec!["one", "two"];
    let element = jsx! {
        <Box flexDirection="column">
            <Text>"now"</Text>
            <Static items={logs}>
                {|log, index| jsx! { <Text key={log}>{index} ": " {log}</Text> }}
            </Static>
        </Box>
    };
    assert_eq!(show(element), "0: one\n1: two\nnow");
    assert_eq!(logs.len(), 2);
}

#[test]
fn transforms_newlines_and_spacers() {
    let element = jsx! {
        <Transform transform={|line, index| format!("{index}{}", line.to_uppercase())}>
            <Text>"a" <Newline /> "b" <Newline count={2} /> "c"</Text>
        </Transform>
    };
    assert_eq!(show(element), "0A\n1B\n2\n3C");
    let element = jsx! { <Box width={5}><Text>"a"</Text><Spacer /><Text>"b"</Text></Box> };
    assert_eq!(show(element), "a   b");
}

mod shapes {
    use ink_tui::prelude::*;

    #[component]
    pub fn Dot(r#type: Option<String>) -> Element {
        jsx! { <Text>{r#type.unwrap_or_else(|| "·".to_owned())}</Text> }
    }
}

#[test]
fn components_can_be_paths_and_props_keywords() {
    assert_eq!(show(jsx! { <Box><shapes::Dot /><shapes::Dot type="o" /></Box> }), "·o");
}

#[component]
fn Counter() -> Element {
    let (count, set_count) = use_state(|| 0);
    use_layout_effect(move || set_count.set(5), ());
    jsx! { <Text>{count}</Text> }
}

#[test]
fn layout_effects_show_up_in_strings() {
    assert_eq!(show(jsx! { <Counter /> }), "5");
}
