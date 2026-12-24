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
    Cells(f32),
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
        pub enum $name { $($(#[$variant_meta])* $variant),+ }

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

keywords!(Position {
    #[default]
    Relative = "relative",
    Absolute = "absolute",
    /// Ignores `top`, `right`, `bottom` and `left`.
    Static = "static",
});

keywords!(FlexDirection {
    #[default]
    Row = "row",
    Column = "column",
    RowReverse = "row-reverse",
    ColumnReverse = "column-reverse",
});

keywords!(FlexWrap {
    #[default]
    NoWrap = "nowrap",
    Wrap = "wrap",
    WrapReverse = "wrap-reverse",
});

keywords!(AlignItems {
    #[default]
    Stretch = "stretch",
    FlexStart = "flex-start",
    Center = "center",
    FlexEnd = "flex-end",
    Baseline = "baseline",
});

keywords!(AlignSelf {
    #[default]
    Auto = "auto",
    FlexStart = "flex-start",
    Center = "center",
    FlexEnd = "flex-end",
    Stretch = "stretch",
    Baseline = "baseline",
});

keywords!(AlignContent {
    #[default]
    FlexStart = "flex-start",
    FlexEnd = "flex-end",
    Center = "center",
    Stretch = "stretch",
    SpaceBetween = "space-between",
    SpaceAround = "space-around",
    SpaceEvenly = "space-evenly",
});

keywords!(JustifyContent {
    #[default]
    FlexStart = "flex-start",
    FlexEnd = "flex-end",
    Center = "center",
    SpaceBetween = "space-between",
    SpaceAround = "space-around",
    SpaceEvenly = "space-evenly",
});

keywords!(Display {
    #[default]
    Flex = "flex",
    None = "none",
});

keywords!(Overflow {
    #[default]
    Visible = "visible",
    Hidden = "hidden",
});

/// The characters a border is drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BorderChars {
    pub top_left: &'static str,
    pub top: &'static str,
    pub top_right: &'static str,
    pub right: &'static str,
    pub bottom_right: &'static str,
    pub bottom: &'static str,
    pub bottom_left: &'static str,
    pub left: &'static str,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BorderStyle {
    Single,
    Double,
    Round,
    Bold,
    SingleDouble,
    DoubleSingle,
    Classic,
    Arrow,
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
    top: Length,
    right: Length,
    bottom: Length,
    left: Length,
    /// Gap between an element's columns.
    column_gap: f32,
    /// Gap between an element's rows.
    row_gap: f32,
    /// Gap between both columns and rows.
    gap: f32,
    margin: f32,
    margin_x: f32,
    margin_y: f32,
    margin_top: f32,
    margin_bottom: f32,
    margin_left: f32,
    margin_right: f32,
    padding: f32,
    padding_x: f32,
    padding_y: f32,
    padding_top: f32,
    padding_bottom: f32,
    padding_left: f32,
    padding_right: f32,
    flex_grow: f32,
    flex_shrink: f32,
    flex_direction: FlexDirection,
    flex_basis: Length,
    flex_wrap: FlexWrap,
    align_items: AlignItems,
    align_self: AlignSelf,
    align_content: AlignContent,
    justify_content: JustifyContent,
    width: Length,
    height: Length,
    min_width: f32,
    min_height: Length,
    max_width: f32,
    max_height: Length,
    /// Width divided by height. Needs at least one of the two to be set.
    aspect_ratio: f32,
    display: Display,
    border_style: BorderStyle,
    border_top: bool,
    border_bottom: bool,
    border_left: bool,
    border_right: bool,
    border_color: Color,
    border_top_color: Color,
    border_bottom_color: Color,
    border_left_color: Color,
    border_right_color: Color,
    border_dim_color: bool,
    border_top_dim_color: bool,
    border_bottom_dim_color: bool,
    border_left_dim_color: bool,
    border_right_dim_color: bool,
    border_background_color: Color,
    border_top_background_color: Color,
    border_bottom_background_color: Color,
    border_left_background_color: Color,
    border_right_background_color: Color,
    /// Shortcut for `overflow_x` and `overflow_y`.
    overflow: Overflow,
    overflow_x: Overflow,
    overflow_y: Overflow,
    /// Shift the content left by this many columns, for scrolling.
    content_offset_x: f32,
    /// Shift the content up by this many rows, for scrolling.
    content_offset_y: f32,
    background_color: Color,
}
