use crate::support::*;

fn number(line: &str, index: usize) -> String {
    line.replace('x', &index.to_string())
}

#[test]
fn nested_transforms_receive_each_explicit_line_with_its_line_index() {
    let element = jsx! { <Text><Transform transform={number}><Text>"xx\nxx"</Text></Transform></Text> };
    assert_eq!(render_debug(100, element), "00\n11");
}

#[test]
fn nested_transform_line_indices_do_not_depend_on_preceding_siblings() {
    let element = jsx! { <Text>"prefix"<Transform transform={number}><Text>"xx"</Text></Transform></Text> };
    assert_eq!(render_debug(100, element), "prefix00");
}
