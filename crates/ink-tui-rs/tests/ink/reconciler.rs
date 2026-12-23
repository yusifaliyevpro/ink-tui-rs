use crate::support::*;

#[component]
fn Suspendable(data: Option<Resource<String>>, text: String) -> Result<Element> {
    let text = match data {
        Some(data) => data.read()?,
        None => text,
    };
    Ok(jsx! { <Text>{text}</Text> })
}

#[test]
fn suspense_hides_nested_text_while_showing_its_fallback() {
    let pending: Resource<String> = Resource::pending();
    let example = |is_pending: bool, has_fallback: bool| {
        jsx! {
            <Box>
                <Text>
                    "Status: "
                    <Suspense fallback={has_fallback.then(|| jsx! { <Text>"Loading"</Text> })}>
                        <Suspendable data={is_pending.then(|| pending.clone())} text="Ready" />
                    </Suspense>
                </Text>
                <Text>"!"</Text>
            </Box>
        }
    };
    let app = start_concurrent(example(false, true));
    assert_eq!(app.last_frame(), "Status: Ready!");
    for (is_pending, has_fallback, expected) in [
        (true, true, "Status: Loading!"),
        (false, true, "Status: Ready!"),
        (true, false, "Status: !"),
        (false, false, "Status: Ready!"),
    ] {
        app.rerender(example(is_pending, has_fallback));
        assert_eq!(app.last_frame(), expected);
    }
}

#[test]
fn resuming_suspense_preserves_display_none() {
    let pending: Resource<String> = Resource::pending();
    let example = |is_pending: bool| {
        jsx! {
            <Suspense fallback={<Text>"Loading"</Text>}>
                <Box display="none"><Text>"Hidden"</Text></Box>
                <Suspendable data={is_pending.then(|| pending.clone())} text="Visible" />
            </Suspense>
        }
    };
    let app = start_concurrent(example(false));
    assert_eq!(app.last_frame(), "Visible");
    app.rerender(example(true));
    assert_eq!(app.last_frame(), "Loading");
    app.rerender(example(false));
    assert_eq!(app.last_frame(), "Visible");
}

/// A component whose content changes looks the same as an app that renders the content directly.
#[component]
fn Test(content: Element) -> Element {
    content
}

fn updates_like_a_new_app(before: Element, after: Element) {
    let app = start(jsx! { <Test content={before} /> });
    assert_eq!(app.last_frame(), start(before).last_frame());
    app.rerender(jsx! { <Test content={after} /> });
    assert_eq!(app.last_frame(), start(after).last_frame());
}

fn column(letters: &[&str]) -> Element {
    jsx! {
        <Box flexDirection="column">
            for letter in letters { <Text key={letter}>{letter}</Text> }
        </Box>
    }
}

cases! { updates_like_a_new_app:
    fn update_child(jsx! { <Text>"A"</Text> }, jsx! { <Text>"B"</Text> });
    fn update_text_node(
        jsx! { <Box><Text>"Hello "</Text><Text>"A"</Text></Box> },
        jsx! { <Box><Text>"Hello "</Text><Text>"B"</Text></Box> },
    );
    fn append_child(column(&["A"]), column(&["A", "B"]));
    fn insert_child_between_other_children(column(&["A", "C"]), column(&["A", "B", "C"]));
    fn remove_child(column(&["A", "B"]), column(&["A"]));
    fn reorder_children(column(&["A", "B"]), column(&["B", "A"]));
    fn remove_style_prop_from_intrinsic_node(
        jsx! { <Box marginLeft={1}><Text>"X"</Text></Box> },
        jsx! { <Box><Text>"X"</Text></Box> },
    );
    fn replace_child_node_with_text(jsx! { <Text><Text color="green">"test"</Text></Text> }, jsx! { <Text>"x"</Text> });
}

#[test]
fn support_suspense() {
    let data = Resource::new(async {
        sleep(Duration::from_millis(100)).await;
        "Hello World".to_owned()
    });
    let example = jsx! {
        <Suspense fallback={<Text>"Loading"</Text>}><Suspendable data={data} text="" /></Suspense>
    };
    let app = start(example);
    assert_eq!(app.last_frame(), "Loading");
    wait(100);
    assert_eq!(app.last_frame(), "Hello World");
}

#[test]
fn support_suspense_with_concurrent_mode() {
    let data = Resource::pending();
    let app = start_concurrent(jsx! {
        <Suspense fallback={<Text>"Loading"</Text>}><Suspendable data={data} text="" /></Suspense>
    });
    assert_eq!(app.last_frame(), "Loading");
    data.resolve("Hello Concurrent World".to_owned());
    assert_eq!(app.last_frame(), "Hello Concurrent World");
}
