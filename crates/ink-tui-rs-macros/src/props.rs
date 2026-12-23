//! The props of the built-in components, for checking them at compile time.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Error, LitStr, Result};

use crate::suggest::closest;

#[derive(Clone, Copy)]
pub enum Kind {
    /// Cells or a factor.
    Number,
    /// Cells, or a percentage as a string.
    Length,
    Bool,
    Color,
    Border,
    /// One of a few strings, which are the variants of an enum in `ink_tui::style`.
    Keyword(&'static str, &'static [(&'static str, &'static str)]),
    Role,
    AriaState,
    /// Any string.
    Text,
    Element,
    Function,
    Style,
    /// A list that the component keeps a copy of.
    Items,
    /// Any other Rust value.
    Value,
}

#[derive(Clone, Copy)]
pub struct Prop {
    pub name: &'static str,
    pub kind: Kind,
}

const fn prop(name: &'static str, kind: Kind) -> Prop {
    Prop { name, kind }
}

use Kind::{Bool, Border, Color, Keyword, Length, Number};

const FLEX_DIRECTION: Kind = Keyword(
    "FlexDirection",
    &[
        ("row", "Row"),
        ("column", "Column"),
        ("row-reverse", "RowReverse"),
        ("column-reverse", "ColumnReverse"),
    ],
);
const FLEX_WRAP: Kind =
    Keyword("FlexWrap", &[("nowrap", "NoWrap"), ("wrap", "Wrap"), ("wrap-reverse", "WrapReverse")]);
const POSITION: Kind =
    Keyword("Position", &[("absolute", "Absolute"), ("relative", "Relative"), ("static", "Static")]);
const ALIGN_ITEMS: Kind = Keyword(
    "AlignItems",
    &[
        ("flex-start", "FlexStart"),
        ("center", "Center"),
        ("flex-end", "FlexEnd"),
        ("stretch", "Stretch"),
        ("baseline", "Baseline"),
    ],
);
const ALIGN_SELF: Kind = Keyword(
    "AlignSelf",
    &[
        ("auto", "Auto"),
        ("flex-start", "FlexStart"),
        ("center", "Center"),
        ("flex-end", "FlexEnd"),
        ("stretch", "Stretch"),
        ("baseline", "Baseline"),
    ],
);
const ALIGN_CONTENT: Kind = Keyword(
    "AlignContent",
    &[
        ("flex-start", "FlexStart"),
        ("flex-end", "FlexEnd"),
        ("center", "Center"),
        ("stretch", "Stretch"),
        ("space-between", "SpaceBetween"),
        ("space-around", "SpaceAround"),
        ("space-evenly", "SpaceEvenly"),
    ],
);
const JUSTIFY_CONTENT: Kind = Keyword(
    "JustifyContent",
    &[
        ("flex-start", "FlexStart"),
        ("flex-end", "FlexEnd"),
        ("center", "Center"),
        ("space-between", "SpaceBetween"),
        ("space-around", "SpaceAround"),
        ("space-evenly", "SpaceEvenly"),
    ],
);
const DISPLAY: Kind = Keyword("Display", &[("flex", "Flex"), ("none", "None")]);
const OVERFLOW: Kind = Keyword("Overflow", &[("visible", "Visible"), ("hidden", "Hidden")]);
const TEXT_WRAP: Kind = Keyword(
    "TextWrap",
    &[
        ("wrap", "Wrap"),
        ("hard", "Hard"),
        ("truncate", "Truncate"),
        ("truncate-end", "TruncateEnd"),
        ("truncate-start", "TruncateStart"),
        ("truncate-middle", "TruncateMiddle"),
    ],
);

pub const STYLE: &[Prop] = &[
    prop("position", POSITION),
    prop("top", Length),
    prop("right", Length),
    prop("bottom", Length),
    prop("left", Length),
    prop("columnGap", Number),
    prop("rowGap", Number),
    prop("gap", Number),
    prop("margin", Number),
    prop("marginX", Number),
    prop("marginY", Number),
    prop("marginTop", Number),
    prop("marginBottom", Number),
    prop("marginLeft", Number),
    prop("marginRight", Number),
    prop("padding", Number),
    prop("paddingX", Number),
    prop("paddingY", Number),
    prop("paddingTop", Number),
    prop("paddingBottom", Number),
    prop("paddingLeft", Number),
    prop("paddingRight", Number),
    prop("flexGrow", Number),
    prop("flexShrink", Number),
    prop("flexDirection", FLEX_DIRECTION),
    prop("flexBasis", Length),
    prop("flexWrap", FLEX_WRAP),
    prop("alignItems", ALIGN_ITEMS),
    prop("alignSelf", ALIGN_SELF),
    prop("alignContent", ALIGN_CONTENT),
    prop("justifyContent", JUSTIFY_CONTENT),
    prop("width", Length),
    prop("height", Length),
    prop("minWidth", Number),
    prop("minHeight", Length),
    prop("maxWidth", Number),
    prop("maxHeight", Length),
    prop("aspectRatio", Number),
    prop("display", DISPLAY),
    prop("borderStyle", Border),
    prop("borderTop", Bool),
    prop("borderBottom", Bool),
    prop("borderLeft", Bool),
    prop("borderRight", Bool),
    prop("borderColor", Color),
    prop("borderTopColor", Color),
    prop("borderBottomColor", Color),
    prop("borderLeftColor", Color),
    prop("borderRightColor", Color),
    prop("borderDimColor", Bool),
    prop("borderTopDimColor", Bool),
    prop("borderBottomDimColor", Bool),
    prop("borderLeftDimColor", Bool),
    prop("borderRightDimColor", Bool),
    prop("borderBackgroundColor", Color),
    prop("borderTopBackgroundColor", Color),
    prop("borderBottomBackgroundColor", Color),
    prop("borderLeftBackgroundColor", Color),
    prop("borderRightBackgroundColor", Color),
    prop("overflow", OVERFLOW),
    prop("overflowX", OVERFLOW),
    prop("overflowY", OVERFLOW),
    prop("contentOffsetX", Number),
    prop("contentOffsetY", Number),
    prop("backgroundColor", Color),
];

const BOX: &[Prop] = &[
    prop("ref", Kind::Value),
    prop("aria-label", Kind::Text),
    prop("aria-hidden", Bool),
    prop("aria-role", Kind::Role),
    prop("aria-state", Kind::AriaState),
];

const TEXT: &[Prop] = &[
    prop("color", Color),
    prop("backgroundColor", Color),
    prop("dimColor", Bool),
    prop("bold", Bool),
    prop("italic", Bool),
    prop("underline", Bool),
    prop("strikethrough", Bool),
    prop("inverse", Bool),
    prop("wrap", TEXT_WRAP),
    prop("aria-label", Kind::Text),
    prop("aria-hidden", Bool),
];

/// A component of this crate, which the macro finds without an import.
pub struct Builtin {
    pub name: &'static str,
    props: [&'static [Prop]; 2],
}

const fn builtin(name: &'static str, props: &'static [Prop]) -> Builtin {
    Builtin { name, props: [props, &[]] }
}

const BUILTINS: &[Builtin] = &[
    Builtin { name: "Box", props: [STYLE, BOX] },
    builtin("Text", TEXT),
    builtin("Newline", &[prop("count", Kind::Value)]),
    builtin("Spacer", &[]),
    builtin("Static", &[prop("items", Kind::Items), prop("style", Kind::Style)]),
    builtin("Transform", &[prop("transform", Kind::Function), prop("accessibilityLabel", Kind::Text)]),
    builtin("Fragment", &[]),
    builtin("Suspense", &[prop("fallback", Kind::Element)]),
    builtin("ErrorBoundary", &[prop("fallback", Kind::Function), prop("onError", Kind::Function)]),
    builtin("StrictMode", &[]),
];

pub fn builtin_component(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|builtin| builtin.name == name)
}

impl Builtin {
    fn all_props(&self) -> impl Iterator<Item = &'static Prop> + Clone {
        self.props.into_iter().flatten()
    }

    pub fn prop(&self, name: &str, span: Span) -> Result<Prop> {
        find_prop(self.all_props(), name, span, &format!("`<{}>`", self.name))
    }
}

pub fn style_prop(name: &str, span: Span) -> Result<Prop> {
    find_prop(STYLE.iter(), name, span, "`style`")
}

fn find_prop(
    props: impl Iterator<Item = &'static Prop> + Clone,
    name: &str,
    span: Span,
    owner: &str,
) -> Result<Prop> {
    if let Some(prop) = props.clone().find(|prop| prop.name == name) {
        return Ok(*prop);
    }
    let mut message = format!("{owner} has no prop `{name}`");
    let camel_case = to_camel_case(name);
    if let Some(suggestion) = closest(&camel_case, props.map(|prop| prop.name)) {
        message += &format!("; did you mean `{suggestion}`?");
    }
    Err(Error::new(span, message))
}

/// The builder method for a prop.
pub fn method(name: &str, span: Span) -> Ident {
    match name {
        "ref" => Ident::new("node_ref", span),
        _ => {
            let name = to_snake_case(name);
            // Props may be named like Rust keywords, for example `type`.
            syn::parse_str::<Ident>(&name)
                .map_or_else(|_| Ident::new_raw(&name, span), |_| Ident::new(&name, span))
        }
    }
}

pub fn to_snake_case(name: &str) -> String {
    let mut snake = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c == '-' {
            snake.push('_');
        } else if c.is_uppercase() {
            snake.push('_');
            snake.extend(c.to_lowercase());
        } else {
            snake.push(c);
        }
    }
    snake
}

fn to_camel_case(name: &str) -> String {
    let mut words = name.split('_');
    let mut camel = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut chars = word.chars();
        camel.extend(chars.next().into_iter().flat_map(char::to_uppercase));
        camel.push_str(chars.as_str());
    }
    camel
}

const BORDERS: &[(&str, &str)] = &[
    ("single", "Single"),
    ("double", "Double"),
    ("round", "Round"),
    ("bold", "Bold"),
    ("singleDouble", "SingleDouble"),
    ("doubleSingle", "DoubleSingle"),
    ("classic", "Classic"),
    ("arrow", "Arrow"),
];

const ROLES: &[(&str, &str)] = &[
    ("button", "Button"),
    ("checkbox", "Checkbox"),
    ("combobox", "Combobox"),
    ("list", "List"),
    ("listbox", "Listbox"),
    ("listitem", "Listitem"),
    ("menu", "Menu"),
    ("menuitem", "Menuitem"),
    ("option", "Option"),
    ("progressbar", "Progressbar"),
    ("radio", "Radio"),
    ("radiogroup", "Radiogroup"),
    ("tab", "Tab"),
    ("tablist", "Tablist"),
    ("table", "Table"),
    ("textbox", "Textbox"),
    ("timer", "Timer"),
    ("toolbar", "Toolbar"),
];

const COLORS: &[(&str, &str)] = &[
    ("black", "Black"),
    ("red", "Red"),
    ("green", "Green"),
    ("yellow", "Yellow"),
    ("blue", "Blue"),
    ("magenta", "Magenta"),
    ("cyan", "Cyan"),
    ("white", "White"),
    ("gray", "Gray"),
    ("grey", "Gray"),
    ("blackBright", "Gray"),
    ("redBright", "RedBright"),
    ("greenBright", "GreenBright"),
    ("yellowBright", "YellowBright"),
    ("blueBright", "BlueBright"),
    ("magentaBright", "MagentaBright"),
    ("cyanBright", "CyanBright"),
    ("whiteBright", "WhiteBright"),
];

/// Check a string given to a prop and turn it into the typed value.
pub fn convert_string(prop: &str, kind: Kind, literal: &LitStr) -> Result<TokenStream> {
    let value = literal.value();
    let fail = |message: String| Err(Error::new(literal.span(), message));
    match kind {
        Kind::Text => Ok(quote!(#literal)),
        Number => fail(format!("`{prop}` is a number: `{prop}={{1}}`")),
        Bool => fail(format!("`{prop}` is either true or false: write `{prop}` or `{prop}={{condition}}`")),
        Length => match value.strip_suffix('%').and_then(|number| number.parse::<f32>().ok()) {
            Some(percent) => Ok(quote!(::ink_tui::style::Length::Percent(#percent))),
            None => fail(format!("`{prop}` is a number, `{prop}={{10}}`, or a percentage, `{prop}=\"50%\"`")),
        },
        Color => convert_color(prop, &value, literal.span()),
        Border => {
            let variant = keyword(prop, &value, BORDERS, literal.span())?;
            Ok(quote!(::ink_tui::style::BorderStyle::#variant))
        }
        Kind::Role => {
            let variant = keyword(prop, &value, ROLES, literal.span())?;
            Ok(quote!(::ink_tui::AriaRole::#variant))
        }
        Keyword(name, values) => {
            let variant = keyword(prop, &value, values, literal.span())?;
            let name = format_ident!("{name}");
            Ok(quote!(::ink_tui::style::#name::#variant))
        }
        Kind::AriaState => fail("`aria-state` is an object: `aria-state={{checked: true}}`".to_owned()),
        Kind::Style => fail("`style` is an object: `style={{marginTop: 1}}`".to_owned()),
        Kind::Function => fail(format!("`{prop}` is a function: `{prop}={{|...| ...}}`")),
        Kind::Element => {
            fail(format!("`{prop}` is an element: `{prop}={{<Text>{}</Text>}}`", quote!(#literal)))
        }
        Kind::Value | Kind::Items => {
            fail(format!("`{prop}` can't be a string; pass a value in braces: `{prop}={{...}}`"))
        }
    }
}

fn keyword(prop: &str, value: &str, values: &[(&str, &str)], span: Span) -> Result<Ident> {
    if let Some((_, variant)) = values.iter().find(|(name, _)| *name == value) {
        return Ok(Ident::new(variant, span));
    }
    let names: Vec<String> = values.iter().map(|(name, _)| format!("\"{name}\"")).collect();
    let mut message = format!("\"{value}\" is not a valid `{prop}`");
    if let Some(suggestion) = closest(value, values.iter().map(|(name, _)| *name)) {
        message += &format!("; did you mean \"{suggestion}\"?");
    }
    message += &format!("\npossible values: {}", names.join(", "));
    Err(Error::new(span, message))
}

fn convert_color(prop: &str, value: &str, span: Span) -> Result<TokenStream> {
    let is_digit = |s: &str| !s.is_empty() && s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(hex) = value.strip_prefix('#') {
        if !matches!(hex.len(), 3 | 6) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::new(
                span,
                format!("\"{value}\" is not a valid color; use \"#rrggbb\" or \"#rgb\""),
            ));
        }
    } else if let Some(channels) = value.strip_prefix("rgb(") {
        let channels: Vec<&str> = channels.trim_end_matches(')').split(',').map(str::trim).collect();
        if channels.len() != 3 || !channels.iter().all(|c| is_digit(c)) || !value.ends_with(')') {
            return Err(Error::new(
                span,
                format!("\"{value}\" is not a valid color; use \"rgb(255, 136, 0)\""),
            ));
        }
    } else if let Some(index) = value.strip_prefix("ansi256(") {
        if !is_digit(index.trim_end_matches(')').trim()) || !value.ends_with(')') {
            return Err(Error::new(span, format!("\"{value}\" is not a valid color; use \"ansi256(208)\"")));
        }
    } else {
        let variant = keyword(prop, value, COLORS, span).map_err(|error| {
            Error::new(span, format!("{error}\nor \"#rrggbb\", \"rgb(r, g, b)\" and \"ansi256(n)\""))
        })?;
        return Ok(quote!(::ink_tui::Color::#variant));
    }
    Ok(quote!(::ink_tui::Color::parse(#value)))
}
