use crate::support::*;
// One of the tests has the same name.
use ink_tui::measure_element as measure;

/// Measures the box around `children` once, and shows the result inside or below.
#[component]
fn Measured(
    describe: fn(ElementMetrics) -> String,
    before: Children,
    #[prop(default)] padding: (i32, i32),
) -> Element {
    let (result, set_result) = use_state(String::new);
    let node = use_ref(None);
    use_effect(move || set_result.set(describe(measure(node.current()))), ());
    jsx! {
        <Box flexDirection="column">
            {before}
            <Box flexDirection="column" paddingLeft={padding.0} paddingTop={padding.1}>
                <Box ref={node}><Text>"Result: " {result}</Text></Box>
            </Box>
        </Box>
    }
}

fn position(metrics: ElementMetrics) -> String {
    format!("{},{}", metrics.x, metrics.y)
}

#[track_caller]
fn assert_result(app: &TestInstance, expected: &str) {
    let frame = app.last_frame();
    assert!(frame.ends_with(&format!("Result: {expected}")), "{frame}");
}

#[test]
fn measure_element() {
    let app = start(jsx! { <Measured describe={|metrics| metrics.width.to_string()} /> });
    assert_eq!(app.frames()[0], "Result:");
    assert_result(&app, "100");
}

/// Measures the height of a list again whenever its length changes.
#[component]
fn List(items: Vec<&'static str>, uses_layout_effect: bool) -> Element {
    let (height, set_height) = use_state(|| 0);
    let node = use_ref(None);
    let update = move || set_height.set(measure(node.current()).height);
    let len = items.len();
    use_effect(
        move || {
            if !uses_layout_effect {
                update()
            }
        },
        len,
    );
    use_layout_effect(
        move || {
            if uses_layout_effect {
                update()
            }
        },
        len,
    );
    jsx! {
        <Box flexDirection="column">
            <Box ref={node} flexDirection="column">
                for item in items { <Text key={item}>{item}</Text> }
            </Box>
            <Text>"Height: " {height}</Text>
        </Box>
    }
}

#[test]
fn measure_element_after_state_update() {
    let app = start(jsx! { <List items={vec![]} /> });
    app.rerender(jsx! { <List items={vec!["line 1", "line 2", "line 3"]} /> });
    assert_eq!(app.last_frame(), "line 1\nline 2\nline 3\nHeight: 3");
}

#[test]
fn measure_element_after_multiple_state_updates() {
    let app = start(jsx! { <List items={vec![]} /> });
    app.rerender(jsx! { <List items={vec!["line 1", "line 2", "line 3"]} /> });
    settle();
    app.rerender(jsx! { <List items={vec!["line 1"]} /> });
    assert_eq!(app.last_frame(), "line 1\nHeight: 1");
}

#[test]
fn measure_element_in_use_layout_effect_after_state_update() {
    let app = start(jsx! { <List items={vec![]} usesLayoutEffect /> });
    app.rerender(jsx! { <List items={vec!["line 1", "line 2", "line 3"]} usesLayoutEffect /> });
    assert_eq!(app.last_frame(), "line 1\nline 2\nline 3\nHeight: 3");
}

#[test]
fn measure_position_of_nested_element_with_padding_offset() {
    let header = jsx! { <Text>"Header"</Text> };
    let app = start(jsx! { <Measured describe={position} padding={(4, 0)} before={header} /> });
    assert_result(&app, "4,1");
}

#[test]
fn measure_position_of_deeply_nested_element_accumulates_offsets() {
    let app = start(jsx! {
        <Box paddingLeft={2} paddingTop={1}><Measured describe={position} padding={(3, 2)} /></Box>
    });
    assert_result(&app, "5,3");
}

#[test]
fn measure_position_accounts_for_margin_offset() {
    let app = start(jsx! {
        <Box flexDirection="column">
            <Box marginLeft={5} marginTop={2}><Measured describe={position} /></Box>
        </Box>
    });
    assert_result(&app, "5,2");
}

#[test]
fn measure_position_sibling_offset_gives_correct_y() {
    let lines = jsx! { <><Text>"Line 1"</Text><Text>"Line 2"</Text></> };
    let app = start(jsx! { <Measured describe={position} before={lines} /> });
    assert_result(&app, "0,2");
}

#[test]
fn static_does_not_affect_layout_tree_coordinates() {
    let statics = jsx! {
        <Static items={["Static A", "Static B"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
    };
    let app = start(jsx! { <Measured describe={position} before={statics} /> });
    assert_eq!(app.last_frame(), "Static A\nStatic B\nResult: 0,0");
}

/// There are no nodes without a layout here, but there are elements that were removed.
#[test]
fn measure_element_returns_zeros_for_node_without_yoga() {
    #[component]
    fn Test(slot: Slot<DomElement>) -> Element {
        let node = use_ref(None);
        use_effect(move || slot.set(node.current().unwrap()), ());
        jsx! { <Box ref={node}><Text>"Test"</Text></Box> }
    }
    let slot = Slot::new();
    let app = start(jsx! { <Test slot={slot} /> });
    assert_eq!(measure(slot.get()).width, 100);
    app.rerender(jsx! {});
    assert_eq!(measure(slot.get()), ElementMetrics::default());
    assert_eq!(measure(None), ElementMetrics::default());
}

#[test]
fn calculate_layout_while_rendering_is_throttled() {
    let app = start_with(jsx! {}, RenderOptions::default());
    app.rerender(jsx! { <Measured describe={|metrics| metrics.width.to_string()} /> });
    wait(50);
    assert!(app.stdout.output().contains("Result: 100\n"));
}

/// Measures a box of a fixed size, with a box inside that is larger.
#[component]
fn Fixed(describe: fn(ElementMetrics) -> String, has_border: bool) -> Element {
    let (result, set_result) = use_state(String::new);
    let node = use_ref(None);
    use_effect(move || set_result.set(describe(measure(node.current()))), ());
    let border = has_border.then_some("round");
    let border = border.and_then(ink_tui::style::BorderStyle::parse);
    jsx! {
        <Box flexDirection="column">
            <Box ref={node} width={12} height={4} overflow="hidden" flexDirection="column" borderStyle={border}>
                <Box width={20} height={5} flexShrink={0} flexGrow={0} />
            </Box>
            <Text>{result}</Text>
        </Box>
    }
}

#[test]
fn measure_element_client_size_with_overflowing_content() {
    let client = |metrics: ElementMetrics| format!("{}x{}", metrics.client_width, metrics.client_height);
    let app = start(jsx! { <Fixed describe={client} /> });
    assert!(app.last_frame().ends_with("12x4"));
}

#[test]
fn measure_element_client_size_excludes_borders() {
    let both = |m: ElementMetrics| format!("{}x{} {}x{}", m.width, m.height, m.client_width, m.client_height);
    let app = start(jsx! { <Fixed describe={both} hasBorder /> });
    assert!(app.last_frame().ends_with("12x4 10x2"));
}
