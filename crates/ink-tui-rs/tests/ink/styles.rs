//! Ink tests these on layout nodes. Here the effect on a rendered box is measured instead.

use crate::support::*;
use ink_tui::style::BoxStyle;

/// Where the inner box ends up, and the size of the outer one.
#[component]
fn Example(style: BoxStyle, is_margin: bool, result: Slot<(ElementMetrics, ElementMetrics)>) -> Element {
    let (outer, inner) = (use_ref(None), use_ref(None));
    use_layout_effect(
        move || result.set((measure_element(outer.current()), measure_element(inner.current()))),
        EveryRender,
    );
    let (outer_style, inner_style) =
        if is_margin { (BoxStyle::new(), style) } else { (style, BoxStyle::new()) };
    ink_tui::Box::new()
        .align_self("flex-start")
        .child(ink_tui::components::Box::from(outer_style).node_ref(outer).child(
            ink_tui::components::Box::from(inner_style).node_ref(inner).child(jsx! { <Text>"X"</Text> }),
        ))
        .into_element()
}

/// The space on the side that `property` is about.
fn space_on(side: &str, style: BoxStyle, is_margin: bool, app: &mut Option<TestInstance>) -> i32 {
    let result = Slot::new();
    let element = jsx! { <Example style={style} isMargin={is_margin} result={result} /> };
    match app {
        Some(app) => app.rerender(element),
        None => *app = Some(start(element)),
    }
    let (outer, inner) = result.get();
    match side {
        "left" => inner.x - outer.x,
        "top" => inner.y - outer.y,
        "right" => outer.x + outer.width - inner.x - inner.width,
        _ => outer.y + outer.height - inner.y - inner.height,
    }
}

type Set = fn(BoxStyle, Option<i32>) -> BoxStyle;

fn restores_shorthand(side: &str, is_margin: bool, set: Set) {
    let shorthand = || if is_margin { BoxStyle::new().margin(2) } else { BoxStyle::new().padding(2) };
    let mut app = None;
    assert_eq!(space_on(side, set(shorthand(), Some(1)), is_margin, &mut app), 1);
    assert_eq!(space_on(side, set(shorthand(), None), is_margin, &mut app), 2);
    assert_eq!(space_on(side, set(shorthand(), Some(0)), is_margin, &mut app), 0);
}

cases! { restores_shorthand:
    fn removing_margin_x_restores_shorthand_margin("left", true, |style, value| style.margin_x(value));
    fn removing_margin_y_restores_shorthand_margin("top", true, |style, value| style.margin_y(value));
    fn removing_margin_left_restores_shorthand_margin("left", true, |style, value| style.margin_left(value));
    fn removing_margin_right_restores_shorthand_margin("right", true, |style, value| style.margin_right(value));
    fn removing_margin_top_restores_shorthand_margin("top", true, |style, value| style.margin_top(value));
    fn removing_margin_bottom_restores_shorthand_margin("bottom", true, |style, value| style.margin_bottom(value));
    fn removing_padding_x_restores_shorthand_padding("left", false, |style, value| style.padding_x(value));
    fn removing_padding_y_restores_shorthand_padding("top", false, |style, value| style.padding_y(value));
    fn removing_padding_left_restores_shorthand_padding("left", false, |style, value| style.padding_left(value));
    fn removing_padding_right_restores_shorthand_padding("right", false, |style, value| style.padding_right(value));
    fn removing_padding_top_restores_shorthand_padding("top", false, |style, value| style.padding_top(value));
    fn removing_padding_bottom_restores_shorthand_padding("bottom", false, |style, value| style.padding_bottom(value));
}

/// 12.5% of 80 cells are 10, and 12% would be less.
fn keeps_fractions(is_width: bool, element: Element) {
    let app = start(jsx! { <Box width={80} height={80} alignItems="flex-start">{element}</Box> });
    let frame = app.last_frame();
    let size = if is_width {
        frame.lines().next().unwrap().chars().count()
    } else {
        frame.matches('│').count() / 2 + 2
    };
    assert_eq!(size, 10, "{frame}");
}

cases! { keeps_fractions:
    fn width_preserves_fractional_percentages(true, jsx! { <Box borderStyle="single" width="12.5%" /> });
    fn height_preserves_fractional_percentages(false, jsx! { <Box borderStyle="single" width={5} height="12.5%" /> });
    fn min_height_preserves_fractional_percentages(false, jsx! { <Box borderStyle="single" width={5} minHeight="12.5%" /> });
    fn max_height_preserves_fractional_percentages(
        false,
        jsx! { <Box borderStyle="single" width={5} height={50} maxHeight="12.5%" /> },
    );
    fn flex_basis_preserves_fractional_percentages(true, jsx! { <Box borderStyle="single" flexBasis="12.5%" /> });
}
