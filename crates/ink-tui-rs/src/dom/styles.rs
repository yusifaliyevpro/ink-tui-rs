//! Port of Ink's `styles`: turns box styles into layout properties.

use ink_tui_yoga::{self as yoga, Dimension, Edge, Gutter, NodeId, Tree};

use crate::style::{
    AlignContent, AlignItems, AlignSelf, BoxStyle, Display, FlexDirection, FlexWrap, JustifyContent, Length,
    Position,
};

fn points(value: Option<f32>) -> yoga::Length {
    value.map_or(yoga::Length::Undefined, yoga::Length::points)
}

fn length(value: Option<Length>) -> Option<yoga::Length> {
    value.map(|value| match value {
        Length::Cells(cells) => yoga::Length::points(cells),
        Length::Percent(percent) => yoga::Length::percent(percent),
    })
}

/// Set every property, so that ones removed by an update fall back to their defaults.
pub fn apply_box(tree: &mut Tree, id: NodeId, style: &BoxStyle) {
    let undefined = yoga::Length::Undefined;
    let auto = yoga::Length::Auto;

    tree.set_position_type(
        id,
        match style.position.unwrap_or_default() {
            Position::Relative => yoga::PositionType::Relative,
            Position::Absolute => yoga::PositionType::Absolute,
            Position::Static => yoga::PositionType::Static,
        },
    );
    for (edge, value) in [
        (Edge::Top, style.top),
        (Edge::Right, style.right),
        (Edge::Bottom, style.bottom),
        (Edge::Left, style.left),
    ] {
        tree.set_position(id, edge, length(value).unwrap_or(undefined));
    }

    for (edge, value) in [
        (Edge::All, style.margin),
        (Edge::Horizontal, style.margin_x),
        (Edge::Vertical, style.margin_y),
        (Edge::Start, style.margin_left),
        (Edge::End, style.margin_right),
        (Edge::Top, style.margin_top),
        (Edge::Bottom, style.margin_bottom),
    ] {
        tree.set_margin(id, edge, points(value));
    }
    for (edge, value) in [
        (Edge::All, style.padding),
        (Edge::Horizontal, style.padding_x),
        (Edge::Vertical, style.padding_y),
        (Edge::Left, style.padding_left),
        (Edge::Right, style.padding_right),
        (Edge::Top, style.padding_top),
        (Edge::Bottom, style.padding_bottom),
    ] {
        tree.set_padding(id, edge, points(value));
    }

    tree.set_flex_grow(id, Some(style.flex_grow.unwrap_or(0.0)));
    tree.set_flex_shrink(id, Some(style.flex_shrink.unwrap_or(1.0)));
    tree.set_flex_wrap(
        id,
        match style.flex_wrap.unwrap_or_default() {
            FlexWrap::NoWrap => yoga::Wrap::NoWrap,
            FlexWrap::Wrap => yoga::Wrap::Wrap,
            FlexWrap::WrapReverse => yoga::Wrap::WrapReverse,
        },
    );
    tree.set_flex_direction(
        id,
        match style.flex_direction.unwrap_or_default() {
            FlexDirection::Row => yoga::FlexDirection::Row,
            FlexDirection::RowReverse => yoga::FlexDirection::RowReverse,
            FlexDirection::Column => yoga::FlexDirection::Column,
            FlexDirection::ColumnReverse => yoga::FlexDirection::ColumnReverse,
        },
    );
    tree.set_flex_basis(id, length(style.flex_basis).unwrap_or(auto));
    tree.set_align_items(
        id,
        match style.align_items.unwrap_or_default() {
            AlignItems::Stretch => yoga::Align::Stretch,
            AlignItems::FlexStart => yoga::Align::FlexStart,
            AlignItems::Center => yoga::Align::Center,
            AlignItems::FlexEnd => yoga::Align::FlexEnd,
            AlignItems::Baseline => yoga::Align::Baseline,
        },
    );
    tree.set_align_self(
        id,
        match style.align_self.unwrap_or_default() {
            AlignSelf::Auto => yoga::Align::Auto,
            AlignSelf::FlexStart => yoga::Align::FlexStart,
            AlignSelf::Center => yoga::Align::Center,
            AlignSelf::FlexEnd => yoga::Align::FlexEnd,
            AlignSelf::Stretch => yoga::Align::Stretch,
            AlignSelf::Baseline => yoga::Align::Baseline,
        },
    );
    tree.set_align_content(
        id,
        match style.align_content.unwrap_or_default() {
            AlignContent::FlexStart => yoga::Align::FlexStart,
            AlignContent::FlexEnd => yoga::Align::FlexEnd,
            AlignContent::Center => yoga::Align::Center,
            AlignContent::Stretch => yoga::Align::Stretch,
            AlignContent::SpaceBetween => yoga::Align::SpaceBetween,
            AlignContent::SpaceAround => yoga::Align::SpaceAround,
            AlignContent::SpaceEvenly => yoga::Align::SpaceEvenly,
        },
    );
    tree.set_justify_content(
        id,
        match style.justify_content.unwrap_or_default() {
            JustifyContent::FlexStart => yoga::Justify::FlexStart,
            JustifyContent::FlexEnd => yoga::Justify::FlexEnd,
            JustifyContent::Center => yoga::Justify::Center,
            JustifyContent::SpaceBetween => yoga::Justify::SpaceBetween,
            JustifyContent::SpaceAround => yoga::Justify::SpaceAround,
            JustifyContent::SpaceEvenly => yoga::Justify::SpaceEvenly,
        },
    );

    tree.set_dimension(id, Dimension::Width, length(style.width).unwrap_or(auto));
    tree.set_dimension(id, Dimension::Height, length(style.height).unwrap_or(auto));
    tree.set_min_dimension(id, Dimension::Width, points(style.min_width));
    tree.set_min_dimension(id, Dimension::Height, length(style.min_height).unwrap_or(undefined));
    tree.set_max_dimension(id, Dimension::Width, points(style.max_width));
    tree.set_max_dimension(id, Dimension::Height, length(style.max_height).unwrap_or(undefined));
    tree.set_aspect_ratio(id, style.aspect_ratio);

    tree.set_display(
        id,
        match style.display.unwrap_or_default() {
            Display::Flex => yoga::Display::Flex,
            Display::None => yoga::Display::None,
        },
    );

    // Unset instead of zero, because edges that aren't set cost nothing.
    let border_width = if style.border_style.is_some() { 1.0 } else { f32::NAN };
    for (edge, is_shown) in [
        (Edge::Top, style.border_top),
        (Edge::Bottom, style.border_bottom),
        (Edge::Left, style.border_left),
        (Edge::Right, style.border_right),
    ] {
        tree.set_border(id, edge, if is_shown == Some(false) { f32::NAN } else { border_width });
    }

    tree.set_gap(id, Gutter::All, points(style.gap));
    tree.set_gap(id, Gutter::Column, points(style.column_gap));
    tree.set_gap(id, Gutter::Row, points(style.row_gap));
}

pub fn apply_text(tree: &mut Tree, id: NodeId) {
    tree.set_flex_grow(id, Some(0.0));
    tree.set_flex_shrink(id, Some(1.0));
    tree.set_flex_direction(id, yoga::FlexDirection::Row);
}
