//! Style properties and how edges, directions and percentages resolve to numbers.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Direction {
    #[default]
    Inherit,
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FlexDirection {
    #[default]
    Column,
    ColumnReverse,
    Row,
    RowReverse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Justify {
    #[default]
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Auto,
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
    Baseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PositionType {
    Static,
    #[default]
    Relative,
    Absolute,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Display {
    #[default]
    Flex,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BoxSizing {
    #[default]
    BorderBox,
    ContentBox,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dimension {
    Width,
    Height,
}

/// Edges that style properties can be set on. More specific edges win.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
    Start,
    End,
    Horizontal,
    Vertical,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhysicalEdge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gutter {
    Column,
    Row,
    All,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Length {
    #[default]
    Undefined,
    Auto,
    Points(f32),
    Percent(f32),
}

impl Length {
    /// Infinite and NaN values count as undefined.
    pub fn points(value: f32) -> Self {
        if value.is_finite() { Self::Points(value) } else { Self::Undefined }
    }

    /// Infinite and NaN values count as undefined.
    pub fn percent(value: f32) -> Self {
        if value.is_finite() { Self::Percent(value) } else { Self::Undefined }
    }

    pub(crate) fn is_defined(self) -> bool {
        self != Self::Undefined
    }

    pub(crate) fn is_auto(self) -> bool {
        self == Self::Auto
    }

    /// The value in points, or NaN when there is none.
    pub(crate) fn resolve(self, reference: f32) -> f32 {
        match self {
            Self::Points(value) => value,
            Self::Percent(value) => value * reference * 0.01,
            Self::Undefined | Self::Auto => f32::NAN,
        }
    }
}

/// Equal within Yoga's tolerance. Two undefined (NaN) values are equal.
pub(crate) fn inexact_eq(a: f32, b: f32) -> bool {
    if a.is_nan() || b.is_nan() { a.is_nan() && b.is_nan() } else { (a - b).abs() < 0.0001 }
}

fn or_zero(value: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value }
}

impl FlexDirection {
    pub(crate) fn is_row(self) -> bool {
        matches!(self, Self::Row | Self::RowReverse)
    }

    pub(crate) fn is_reverse(self) -> bool {
        matches!(self, Self::RowReverse | Self::ColumnReverse)
    }

    /// Rows run the other way in right-to-left layouts.
    pub(crate) fn resolve(self, direction: Direction) -> Self {
        match (self, direction) {
            (Self::Row, Direction::Rtl) => Self::RowReverse,
            (Self::RowReverse, Direction::Rtl) => Self::Row,
            _ => self,
        }
    }

    pub(crate) fn cross(self, direction: Direction) -> Self {
        if self.is_row() { Self::Column } else { Self::Row.resolve(direction) }
    }

    pub(crate) fn dimension(self) -> Dimension {
        if self.is_row() { Dimension::Width } else { Dimension::Height }
    }

    pub(crate) fn flex_start(self) -> PhysicalEdge {
        match self {
            Self::Column => PhysicalEdge::Top,
            Self::ColumnReverse => PhysicalEdge::Bottom,
            Self::Row => PhysicalEdge::Left,
            Self::RowReverse => PhysicalEdge::Right,
        }
    }

    pub(crate) fn flex_end(self) -> PhysicalEdge {
        match self {
            Self::Column => PhysicalEdge::Bottom,
            Self::ColumnReverse => PhysicalEdge::Top,
            Self::Row => PhysicalEdge::Right,
            Self::RowReverse => PhysicalEdge::Left,
        }
    }

    pub(crate) fn inline_start(self, direction: Direction) -> PhysicalEdge {
        match (self.is_row(), direction) {
            (true, Direction::Rtl) => PhysicalEdge::Right,
            (true, _) => PhysicalEdge::Left,
            (false, _) => PhysicalEdge::Top,
        }
    }

    pub(crate) fn inline_end(self, direction: Direction) -> PhysicalEdge {
        match (self.is_row(), direction) {
            (true, Direction::Rtl) => PhysicalEdge::Left,
            (true, _) => PhysicalEdge::Right,
            (false, _) => PhysicalEdge::Bottom,
        }
    }
}

/// One length per [`Edge`]. Most boxes have none, and are smaller and faster to look up that way.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Edges(Option<Box<[Length; 9]>>);

impl Edges {
    pub fn get(&self, edge: Edge) -> Length {
        self.0.as_ref().map_or(Length::Undefined, |lengths| lengths[edge as usize])
    }

    pub(crate) fn set(&mut self, edge: Edge, value: Length) {
        if value.is_defined() || self.0.is_some() {
            self.0.get_or_insert_default()[edge as usize] = value;
        }
    }

    /// A value for each physical edge, which is zero without any lengths.
    pub(crate) fn on_every_side(&self, value: impl Fn(PhysicalEdge) -> f32) -> [f32; 4] {
        if self.0.is_none() {
            return [0.0; 4];
        }
        [PhysicalEdge::Left, PhysicalEdge::Top, PhysicalEdge::Right, PhysicalEdge::Bottom].map(value)
    }

    /// The most specific length that applies to a physical edge.
    pub(crate) fn resolve(&self, edge: PhysicalEdge, direction: Direction) -> Length {
        let Some(lengths) = &self.0 else { return Length::Undefined };
        let first_defined = |edges: [Edge; 3]| {
            edges
                .into_iter()
                .map(|edge| lengths[edge as usize])
                .find(|length| length.is_defined())
                .unwrap_or(lengths[Edge::All as usize])
        };
        // `Start` and `End` depend on the direction and only apply once it is known.
        let (at_start, at_end) = match direction {
            Direction::Ltr => (Edge::Start, Edge::End),
            Direction::Rtl => (Edge::End, Edge::Start),
            Direction::Inherit => (Edge::Left, Edge::Right),
        };
        match edge {
            PhysicalEdge::Left => first_defined([at_start, Edge::Left, Edge::Horizontal]),
            PhysicalEdge::Right => first_defined([at_end, Edge::Right, Edge::Horizontal]),
            PhysicalEdge::Top => first_defined([Edge::Top, Edge::Vertical, Edge::All]),
            PhysicalEdge::Bottom => first_defined([Edge::Bottom, Edge::Vertical, Edge::All]),
        }
    }

    fn any_defined(&self, edges: &[Edge]) -> bool {
        self.0.is_some() && edges.iter().any(|&edge| self.get(edge).is_defined())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    pub direction: Direction,
    pub flex_direction: FlexDirection,
    pub justify_content: Justify,
    pub align_content: Align,
    pub align_items: Align,
    pub align_self: Align,
    pub position_type: PositionType,
    pub flex_wrap: Wrap,
    pub overflow: Overflow,
    pub display: Display,
    pub box_sizing: BoxSizing,
    pub flex: Option<f32>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub flex_basis: Length,
    pub margin: Edges,
    pub position: Edges,
    pub padding: Edges,
    pub border: Edges,
    pub gap: [Length; 3],
    pub dimensions: [Length; 2],
    pub min_dimensions: [Length; 2],
    pub max_dimensions: [Length; 2],
    pub aspect_ratio: Option<f32>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            direction: Direction::default(),
            flex_direction: FlexDirection::default(),
            justify_content: Justify::default(),
            align_content: Align::FlexStart,
            align_items: Align::Stretch,
            align_self: Align::Auto,
            position_type: PositionType::default(),
            flex_wrap: Wrap::default(),
            overflow: Overflow::default(),
            display: Display::default(),
            box_sizing: BoxSizing::default(),
            flex: None,
            flex_grow: None,
            flex_shrink: None,
            flex_basis: Length::Auto,
            margin: Edges::default(),
            position: Edges::default(),
            padding: Edges::default(),
            border: Edges::default(),
            gap: [Length::Undefined; 3],
            dimensions: [Length::Auto; 2],
            min_dimensions: [Length::Undefined; 2],
            max_dimensions: [Length::Undefined; 2],
            aspect_ratio: None,
        }
    }
}

impl Style {
    pub(crate) fn is_absolute(&self) -> bool {
        self.position_type == PositionType::Absolute
    }

    pub(crate) fn is_hidden(&self) -> bool {
        self.display == Display::None
    }

    pub(crate) fn margin_at(&self, edge: PhysicalEdge, direction: Direction, width: f32) -> f32 {
        or_zero(self.margin.resolve(edge, direction).resolve(width))
    }

    pub(crate) fn has_auto_margin(&self, edge: PhysicalEdge, direction: Direction) -> bool {
        self.margin.resolve(edge, direction).is_auto()
    }

    /// Total margin along an axis, which is the same for every direction.
    pub(crate) fn margin_along(&self, axis: FlexDirection, width: f32) -> f32 {
        if self.margin.0.is_none() {
            return 0.0;
        }
        self.margin_at(axis.inline_start(Direction::Ltr), Direction::Ltr, width)
            + self.margin_at(axis.inline_end(Direction::Ltr), Direction::Ltr, width)
    }

    pub(crate) fn inset_at(&self, edge: PhysicalEdge, direction: Direction, size: f32) -> f32 {
        or_zero(self.position.resolve(edge, direction).resolve(size))
    }

    pub(crate) fn has_inset(&self, edge: PhysicalEdge, direction: Direction) -> bool {
        !matches!(self.position.resolve(edge, direction), Length::Undefined | Length::Auto)
    }

    /// Whether any inset is set along an axis, `auto` included.
    pub(crate) fn has_insets_along(&self, is_row: bool) -> bool {
        self.position.any_defined(if is_row {
            &[Edge::Left, Edge::Right, Edge::All, Edge::Horizontal, Edge::Start, Edge::End]
        } else {
            &[Edge::Top, Edge::Bottom, Edge::All, Edge::Vertical]
        })
    }

    pub(crate) fn border_at(&self, edge: PhysicalEdge, direction: Direction) -> f32 {
        self.border.resolve(edge, direction).resolve(0.0).max(0.0)
    }

    pub(crate) fn border_along(&self, axis: FlexDirection) -> f32 {
        self.border_at(axis.inline_start(Direction::Ltr), Direction::Ltr)
            + self.border_at(axis.inline_end(Direction::Ltr), Direction::Ltr)
    }

    pub(crate) fn padding_at(&self, edge: PhysicalEdge, direction: Direction, width: f32) -> f32 {
        self.padding.resolve(edge, direction).resolve(width).max(0.0)
    }

    pub(crate) fn padding_and_border_at(&self, edge: PhysicalEdge, direction: Direction, width: f32) -> f32 {
        self.padding_at(edge, direction, width) + self.border_at(edge, direction)
    }

    pub(crate) fn padding_and_border_along(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        if self.padding.0.is_none() && self.border.0.is_none() {
            return 0.0;
        }
        self.padding_and_border_at(axis.inline_start(direction), direction, width)
            + self.padding_and_border_at(axis.inline_end(direction), direction, width)
    }

    pub(crate) fn gap_along(&self, axis: FlexDirection, size: f32) -> f32 {
        let specific = self.gap[if axis.is_row() { Gutter::Column } else { Gutter::Row } as usize];
        let gap = if specific.is_defined() { specific } else { self.gap[Gutter::All as usize] };
        gap.resolve(size).max(0.0)
    }

    /// A content-box size includes padding and border on top of the given length.
    pub(crate) fn resolve_size(
        &self,
        length: Length,
        dimension: Dimension,
        direction: Direction,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        let value = length.resolve(reference);
        if self.box_sizing == BoxSizing::BorderBox {
            return value;
        }
        let axis = match dimension {
            Dimension::Width => FlexDirection::Row,
            Dimension::Height => FlexDirection::Column,
        };
        value
            + or_zero(
                self.padding_and_border_at(axis.flex_start(), direction, owner_width)
                    + self.padding_and_border_at(axis.flex_end(), direction, owner_width),
            )
    }

    /// Whether there is a minimum or maximum size. Most boxes have none.
    pub(crate) fn has_limits(&self, dimension: Dimension) -> bool {
        self.min_dimensions[dimension as usize].is_defined()
            || self.max_dimensions[dimension as usize].is_defined()
    }

    pub(crate) fn min_size(&self, dim: Dimension, direction: Direction, reference: f32, width: f32) -> f32 {
        self.resolve_size(self.min_dimensions[dim as usize], dim, direction, reference, width)
    }

    pub(crate) fn max_size(&self, dim: Dimension, direction: Direction, reference: f32, width: f32) -> f32 {
        self.resolve_size(self.max_dimensions[dim as usize], dim, direction, reference, width)
    }
}
