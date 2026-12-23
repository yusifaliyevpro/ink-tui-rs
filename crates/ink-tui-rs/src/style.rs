//! Layout and appearance properties shared by the components.

/// How text that is wider than its container is fitted.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextWrap {
    #[default]
    Wrap,
    /// Fill every row, breaking inside words.
    Hard,
    Truncate,
    TruncateStart,
    TruncateMiddle,
    TruncateEnd,
}
