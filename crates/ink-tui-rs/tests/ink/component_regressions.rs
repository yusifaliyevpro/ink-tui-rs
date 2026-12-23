use crate::support::*;

fn updates_layout(concurrent: bool, is_nested: bool) {
    let example = |replaces_spaces: bool| {
        let replace =
            move |text: &str, _| if replaces_spaces { text.replace(' ', "x") } else { text.to_owned() };
        let content = jsx! { <Transform transform={replace}><Text>"ab cd ef"</Text></Transform> };
        jsx! {
            <Box flexDirection="column" width={4}>
                <Text>if is_nested { <Text>{content}</Text> } else { {content} }</Text>
                <Text>"!"</Text>
            </Box>
        }
    };
    let options = RenderOptions { debug: true, concurrent, ..RenderOptions::default() };
    let app = start_with(example(false), options);
    assert_eq!(app.last_frame(), "ab\ncd\nef\n!");
    // Both texts have eight columns. Only where words end is different.
    app.rerender(example(true));
    assert_eq!(app.last_frame(), "abxc\ndxef\n!");
    app.rerender(example(false));
    assert_eq!(app.last_frame(), "ab\ncd\nef\n!");
}

cases! { updates_layout:
    fn changing_nested_transform_wrap_points_updates_layout_concurrent_false_deeply_nested_false(false, false);
    fn changing_nested_transform_wrap_points_updates_layout_concurrent_false_deeply_nested_true(false, true);
    fn changing_nested_transform_wrap_points_updates_layout_concurrent_true_deeply_nested_false(true, false);
    fn changing_nested_transform_wrap_points_updates_layout_concurrent_true_deeply_nested_true(true, true);
}
