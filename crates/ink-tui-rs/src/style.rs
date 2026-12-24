//! Layout and appearance properties, and the values they accept.

use std::rc::Rc;

use crate::text::color::Color;

/// Converts whatever a prop was given into its value, or `None` to leave it unset.
///
/// This is what lets `width={20}`, `width="50%"` and `width={Some(20)}` all work.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be used as a value for this prop",
    label = "this prop expects `{T}`"
)]
pub trait IntoProp<T> {
    /// Convert it.
    fn into_prop(self) -> Option<T>;
}

macro_rules! into_prop {
    ($target:ty: $($source:ty),+ => $convert:expr) => {$(
        impl IntoProp<$target> for $source {
            #[inline]
            fn into_prop(self) -> Option<$target> {
                Some($convert(self))
            }
        }

        impl IntoProp<$target> for Option<$source> {
            #[inline]
            fn into_prop(self) -> Option<$target> {
                self.map($convert)
            }
        }
    )+};
}

into_prop!(bool: bool => |value| value);
into_prop!(f32: f32 => |value| value);
into_prop!(f32: i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f64 => |value| value as f32);
into_prop!(Length: f32 => Length::Cells);
into_prop!(Length: i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f64 => |value| Length::Cells(value as f32));
into_prop!(Length: Length => |value| value);
into_prop!(Length: &str => Length::parse);
into_prop!(Length: String => |value: String| Length::parse(&value));
into_prop!(Length: &String => |value: &String| Length::parse(value));
into_prop!(Rc<str>: Rc<str>, &str, String => Rc::from);
into_prop!(Rc<str>: &String => |value: &String| Rc::from(value.as_str()));
into_prop!(Color: Color => |value| value);
into_prop!(Color: &str => Color::parse);
into_prop!(Color: String => |value: String| Color::parse(&value));
into_prop!(Color: &String => |value: &String| Color::parse(value));

/// A number of cells, or a percentage of the parent's size such as `"50%"`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    /// Columns or rows of the terminal.
    Cells(f32),
    /// Percent of the parent's size.
    Percent(f32),
}

impl Length {
    /// Strings are percentages, as in Ink. Anything that isn't a number is ignored by the layout.
    pub fn parse(value: &str) -> Self {
        let value = value.trim();
        let end = value.find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+')).unwrap_or(value.len());
        Self::Percent(value[..end].parse().unwrap_or(f32::NAN))
    }
}

macro_rules! keywords {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $keyword:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
        pub enum $name {
            $(#[doc = concat!("`\"", $keyword, "\"`")] #[doc = ""] $(#[$variant_meta])* $variant),+
        }

        impl $name {
            /// The value for one of Ink's strings, for example `"row-reverse"`.
            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $($keyword => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        into_prop!($name: $name => |value| value);

        /// Unknown strings are ignored, as they are in Ink.
        impl IntoProp<$name> for &str {
            fn into_prop(self) -> Option<$name> {
                $name::parse(self)
            }
        }
    };
}

keywords!(
    /// How text that is wider than its container is fitted.
    TextWrap {
        #[default]
        Wrap = "wrap",
        /// Fill every row, breaking inside words.
        Hard = "hard",
        Truncate = "truncate",
        TruncateStart = "truncate-start",
        TruncateMiddle = "truncate-middle",
        TruncateEnd = "truncate-end",
    }
);

impl TextWrap {
    pub(crate) fn truncates(self) -> bool {
        !matches!(self, Self::Wrap | Self::Hard)
    }
}

keywords!(
    /// What a box is positioned against.
    Position {
    #[default]
    Relative = "relative",
    Absolute = "absolute",
    /// Ignores `top`, `right`, `bottom` and `left`.
    Static = "static",
});

keywords!(
    /// The direction that children follow each other in.
    FlexDirection {
    #[default]
    Row = "row",
    Column = "column",
    RowReverse = "row-reverse",
    ColumnReverse = "column-reverse",
});

keywords!(
    /// Whether children that don't fit go to another line.
    FlexWrap {
    #[default]
    NoWrap = "nowrap",
    Wrap = "wrap",
    WrapReverse = "wrap-reverse",
});

keywords!(
    /// Where children go across their direction.
    AlignItems {
    #[default]
    Stretch = "stretch",
    FlexStart = "flex-start",
    Center = "center",
    FlexEnd = "flex-end",
    Baseline = "baseline",
});

keywords!(
    /// Overrides [`AlignItems`] of the parent for one child.
    AlignSelf {
    #[default]
    Auto = "auto",
    FlexStart = "flex-start",
    Center = "center",
    FlexEnd = "flex-end",
    Stretch = "stretch",
    Baseline = "baseline",
});

keywords!(
    /// Where lines of wrapped children go.
    AlignContent {
    #[default]
    FlexStart = "flex-start",
    FlexEnd = "flex-end",
    Center = "center",
    Stretch = "stretch",
    SpaceBetween = "space-between",
    SpaceAround = "space-around",
    SpaceEvenly = "space-evenly",
});

keywords!(
    /// Where children go along their direction, if there is space left.
    JustifyContent {
    #[default]
    FlexStart = "flex-start",
    FlexEnd = "flex-end",
    Center = "center",
    SpaceBetween = "space-between",
    SpaceAround = "space-around",
    SpaceEvenly = "space-evenly",
});

keywords!(
    /// Whether a box is shown.
    Display {
    #[default]
    Flex = "flex",
    None = "none",
});

keywords!(
    /// What happens to content that doesn't fit.
    Overflow {
    #[default]
    Visible = "visible",
    Hidden = "hidden",
});

/// The characters a border is drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BorderChars {
    /// Top left corner.
    pub top_left: &'static str,
    /// Top edge.
    pub top: &'static str,
    /// Top right corner.
    pub top_right: &'static str,
    /// Right edge.
    pub right: &'static str,
    /// Bottom right corner.
    pub bottom_right: &'static str,
    /// Bottom edge.
    pub bottom: &'static str,
    /// Bottom left corner.
    pub bottom_left: &'static str,
    /// Left edge.
    pub left: &'static str,
}

/// How a border looks. In `jsx!`, these are strings such as `"round"`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BorderStyle {
    /// `┌─┐`
    Single,
    /// `╔═╗`
    Double,
    /// `╭─╮`
    Round,
    /// `┏━┓`
    Bold,
    /// `╓─╖`, with double lines at the sides.
    SingleDouble,
    /// `╒═╕`, with double lines at the top and bottom.
    DoubleSingle,
    /// `+-+`, which works everywhere.
    Classic,
    /// `↘↓↙`
    Arrow,
    /// Your own characters.
    Custom(Rc<BorderChars>),
}

into_prop!(BorderStyle: BorderStyle => |value| value);
into_prop!(BorderStyle: BorderChars => |chars| BorderStyle::Custom(Rc::new(chars)));

/// Unknown names draw no border.
impl IntoProp<BorderStyle> for &str {
    fn into_prop(self) -> Option<BorderStyle> {
        BorderStyle::parse(self)
    }
}

impl BorderStyle {
    /// The style for one of Ink's names, for example `"round"`.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "single" => Self::Single,
            "double" => Self::Double,
            "round" => Self::Round,
            "bold" => Self::Bold,
            "singleDouble" => Self::SingleDouble,
            "doubleSingle" => Self::DoubleSingle,
            "classic" => Self::Classic,
            "arrow" => Self::Arrow,
            _ => return None,
        })
    }

    /// The characters it is drawn with.
    pub fn chars(&self) -> BorderChars {
        // Clockwise from the top left corner.
        let [top_left, top, top_right, right, bottom_right, bottom, bottom_left, left] = match self {
            Self::Single => ["┌", "─", "┐", "│", "┘", "─", "└", "│"],
            Self::Double => ["╔", "═", "╗", "║", "╝", "═", "╚", "║"],
            Self::Round => ["╭", "─", "╮", "│", "╯", "─", "╰", "│"],
            Self::Bold => ["┏", "━", "┓", "┃", "┛", "━", "┗", "┃"],
            Self::SingleDouble => ["╓", "─", "╖", "║", "╜", "─", "╙", "║"],
            Self::DoubleSingle => ["╒", "═", "╕", "│", "╛", "═", "╘", "│"],
            Self::Classic => ["+", "-", "+", "|", "+", "-", "+", "|"],
            Self::Arrow => ["↘", "↓", "↙", "←", "↖", "↑", "↗", "→"],
            Self::Custom(chars) => return **chars,
        };
        BorderChars { top_left, top, top_right, right, bottom_right, bottom, bottom_left, left }
    }
}

macro_rules! box_style {
    ($($(#[$meta:meta])* $name:ident: $type:ty),+ $(,)?) => {
        /// Every style property of a [`Box`](crate::Box). Unset properties use Ink's defaults.
        #[derive(Clone, PartialEq, Debug, Default)]
        pub struct BoxStyle { $($(#[$meta])* pub $name: Option<$type>),+ }

        impl BoxStyle {
            /// Without any properties.
            pub fn new() -> Self {
                Self::default()
            }

            $($(#[$meta])*
            #[must_use]
            pub fn $name(mut self, value: impl IntoProp<$type>) -> Self {
                self.$name = value.into_prop();
                self
            })+
        }

        impl crate::components::Box {
            $($(#[$meta])*
            #[must_use]
            pub fn $name(mut self, value: impl IntoProp<$type>) -> Self {
                self.props().style.$name = value.into_prop();
                self
            })+
        }
    };
}

box_style! {
    /// `static` elements ignore `top`, `right`, `bottom` and `left`.
    position: Position,
    /// Distance from the top edge of what it is positioned against.
    top: Length,
    /// Distance from the right edge of what it is positioned against.
    right: Length,
    /// Distance from the bottom edge of what it is positioned against.
    bottom: Length,
    /// Distance from the left edge of what it is positioned against.
    left: Length,
    /// Gap between an element's columns.
    column_gap: f32,
    /// Gap between an element's rows.
    row_gap: f32,
    /// Gap between both columns and rows.
    gap: f32,
    /// Space around the box.
    margin: f32,
    /// Space to the left and right of the box.
    margin_x: f32,
    /// Space above and below the box.
    margin_y: f32,
    /// Space above the box.
    margin_top: f32,
    /// Space below the box.
    margin_bottom: f32,
    /// Space to the left of the box.
    margin_left: f32,
    /// Space to the right of the box.
    margin_right: f32,
    /// Space between the border and the content.
    padding: f32,
    /// Space to the left and right of the content.
    padding_x: f32,
    /// Space above and below the content.
    padding_y: f32,
    /// Space above the content.
    padding_top: f32,
    /// Space below the content.
    padding_bottom: f32,
    /// Space to the left of the content.
    padding_left: f32,
    /// Space to the right of the content.
    padding_right: f32,
    /// Its share of the space that is left.
    flex_grow: f32,
    /// Its share of the space that is missing. Defaults to 1.
    flex_shrink: f32,
    /// The direction that children follow each other in.
    flex_direction: FlexDirection,
    /// Size along the direction of the parent, before growing or shrinking.
    flex_basis: Length,
    /// Whether children that don't fit go to another line.
    flex_wrap: FlexWrap,
    /// Where children go across their direction.
    align_items: AlignItems,
    /// Overrides `align_items` of the parent.
    align_self: AlignSelf,
    /// Where lines of wrapped children go.
    align_content: AlignContent,
    /// Where children go along their direction, if there is space left.
    justify_content: JustifyContent,
    /// Width in columns, or in percent of the parent.
    width: Length,
    /// Height in rows, or in percent of the parent.
    height: Length,
    /// Smallest width in columns.
    min_width: f32,
    /// Smallest height in rows, or in percent of the parent.
    min_height: Length,
    /// Largest width in columns.
    max_width: f32,
    /// Largest height in rows, or in percent of the parent.
    max_height: Length,
    /// Width divided by height. Needs at least one of the two to be set.
    aspect_ratio: f32,
    /// Whether the box is shown.
    display: Display,
    /// Draw a border, for example `"round"`.
    border_style: BorderStyle,
    /// Draw the top edge of the border. Defaults to true.
    border_top: bool,
    /// Draw the bottom edge of the border. Defaults to true.
    border_bottom: bool,
    /// Draw the left edge of the border. Defaults to true.
    border_left: bool,
    /// Draw the right edge of the border. Defaults to true.
    border_right: bool,
    /// Color of the border.
    border_color: Color,
    /// Color of the top edge of the border.
    border_top_color: Color,
    /// Color of the bottom edge of the border.
    border_bottom_color: Color,
    /// Color of the left edge of the border.
    border_left_color: Color,
    /// Color of the right edge of the border.
    border_right_color: Color,
    /// Make the border less bright.
    border_dim_color: bool,
    /// Make the top edge of the border less bright.
    border_top_dim_color: bool,
    /// Make the bottom edge of the border less bright.
    border_bottom_dim_color: bool,
    /// Make the left edge of the border less bright.
    border_left_dim_color: bool,
    /// Make the right edge of the border less bright.
    border_right_dim_color: bool,
    /// Background color of the border.
    border_background_color: Color,
    /// Background color of the top edge of the border.
    border_top_background_color: Color,
    /// Background color of the bottom edge of the border.
    border_bottom_background_color: Color,
    /// Background color of the left edge of the border.
    border_left_background_color: Color,
    /// Background color of the right edge of the border.
    border_right_background_color: Color,
    /// Shortcut for `overflow_x` and `overflow_y`.
    overflow: Overflow,
    /// What happens to content that is too wide.
    overflow_x: Overflow,
    /// What happens to content that is too high.
    overflow_y: Overflow,
    /// Shift the content left by this many columns, for scrolling.
    content_offset_x: f32,
    /// Shift the content up by this many rows, for scrolling.
    content_offset_y: f32,
    /// Fill the box with a color. Text inside has the same background.
    background_color: Color,
}
