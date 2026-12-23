//! Port of Ink's `examples/scroll`.

use ink_tui::prelude::*;

#[component]
fn ScrollView(height: i32, children: Children) -> Element {
    let view = use_ref(None);
    let content = use_ref(None);
    let view_size = use_box_metrics(view);
    let content_size = use_box_metrics(content);
    let (requested, set_requested) = use_state(|| (0, 0));
    let max_top = (content_size.height - view_size.client_height).max(0);
    let max_left = (content_size.width - view_size.client_width).max(0);

    // Also needed here, because the maximum shrinks when the content gets shorter or the terminal
    // gets wider.
    let clamp = move |(top, left): (i32, i32)| (top.clamp(0, max_top), left.clamp(0, max_left));
    let (scroll_top, scroll_left) = clamp(requested);

    use_input(move |_, key| {
        set_requested.update(move |requested| {
            let (top, left) = clamp(requested);
            clamp(if key.up_arrow {
                (top - 1, left)
            } else if key.down_arrow {
                (top + 1, left)
            } else if key.left_arrow {
                (top, left - 2)
            } else if key.right_arrow {
                (top, left + 2)
            } else {
                (top, left)
            })
        });
    });

    jsx! {
        <Box flexDirection="column">
            <Box
                ref={view}
                height={height}
                overflow="hidden"
                contentOffsetY={scroll_top}
                contentOffsetX={scroll_left}
                flexDirection="column"
                borderStyle="round"
            >
                // Without flexShrink={0} the content would be squeezed into the view. The width makes
                // it wider than the view, or there would be nothing to scroll sideways.
                <Box ref={content} flexDirection="column" flexShrink={0} width={140}>
                    {children}
                </Box>
            </Box>
            <Text dimColor>
                {format!(
                    "scrollTop={scroll_top}/{max_top} scrollLeft={scroll_left}/{max_left} client={}x{} content={}x{} (arrows to scroll, q to quit)",
                    view_size.client_width, view_size.client_height, content_size.width, content_size.height,
                )}
            </Text>
        </Box>
    }
}

fn line(index: usize) -> String {
    let number = index + 1;
    if index.is_multiple_of(5) {
        format!("Line {number:02} ◀ marker {} end-of-line-{number} ▶", "·".repeat(100))
    } else {
        format!("Line {number:02} ")
    }
}

#[component]
pub fn Demo() -> Element {
    let app = use_app();

    use_input(move |input, _| {
        if input == "q" {
            app.exit();
        }
    });

    jsx! {
        <ScrollView height={10}>
            for index in 0..40 {
                <Text key={index} wrap="truncate">{line(index)}</Text>
            }
        </ScrollView>
    }
}

fn main() -> Result {
    render(jsx! { <Demo /> }).wait_until_exit()
}
