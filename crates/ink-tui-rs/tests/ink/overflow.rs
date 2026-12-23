use crate::support::*;

#[test]
fn vertical_clipping_preserves_transform_line_indices() {
    let element = jsx! {
        <Box height={2} overflow="hidden" contentOffsetY={1}>
            <Box flexDirection="column" flexShrink={0}>
                <Transform transform={|line, index| line.replace('x', &index.to_string())}>
                    <Text>"xx\nxx\nxx"</Text>
                </Transform>
            </Box>
        </Box>
    };
    assert_eq!(render_debug(100, element), "11\n22");
}
