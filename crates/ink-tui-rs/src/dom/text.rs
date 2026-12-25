//! Port of Ink's `squash-text-nodes`: merges nested text into one styled string.

use std::borrow::Cow;
use std::rc::Rc;

use super::{Dom, Node, NodeKind, TextKind};
use crate::components::TextProps;
use crate::runtime::Str;
use crate::style::TextWrap;
use crate::text::color::{Color, Layer, Modifier, color_level, colorize};
use crate::text::is_printable_ascii;
use crate::text::sanitize::sanitize_ansi;
use crate::text::wrap::{WrapMode, wrap_ansi};

impl TextKind {
    pub fn wrap(&self) -> TextWrap {
        match self {
            Self::Styled { props, .. } => props.wrap,
            Self::Transform(_) => TextWrap::Wrap,
        }
    }

    /// Whether [`TextKind::apply`] changes anything.
    pub fn has_effect(&self) -> bool {
        match self {
            Self::Styled { props, background } => props.is_styled() || *background != Color::Unset,
            Self::Transform(transform) => transform.is_some(),
        }
    }

    /// Style or transform one line of text.
    pub fn apply<'a>(&self, line: &'a str, index: usize) -> Cow<'a, str> {
        match self {
            Self::Styled { props, background } => style_line(props, *background, line),
            Self::Transform(Some(transform)) => Cow::Owned(transform.call(line, index)),
            Self::Transform(None) => Cow::Borrowed(line),
        }
    }
}

fn style_line<'a>(props: &TextProps, background: Color, line: &'a str) -> Cow<'a, str> {
    let mut line = Cow::Borrowed(line);
    let mut apply = |style: &dyn Fn(&str) -> Option<String>| {
        if let Some(styled) = style(&line) {
            line = Cow::Owned(styled);
        }
    };
    let owned = |styled: Cow<'_, str>| match styled {
        Cow::Owned(styled) => Some(styled),
        Cow::Borrowed(_) => None,
    };
    if props.dim_color {
        apply(&|line| owned(Modifier::Dim.apply(line)));
    }
    apply(&|line| owned(colorize(line, props.color, Layer::Foreground)));
    apply(&|line| owned(colorize(line, background, Layer::Background)));
    for (is_set, modifier) in [
        (props.bold, Modifier::Bold),
        (props.italic, Modifier::Italic),
        (props.underline, Modifier::Underline),
        (props.strikethrough, Modifier::Strikethrough),
        (props.inverse, Modifier::Inverse),
    ] {
        if is_set {
            apply(&|line| owned(modifier.apply(line)));
        }
    }
    line
}

impl Dom {
    /// The content of a text node with the styles of nested text, but not its own.
    pub(crate) fn squash(&self, node: &Node) -> Rc<str> {
        let level = color_level();
        if let Some((_, text)) = node.squashed.borrow().as_ref().filter(|(known, _)| *known == level) {
            return Rc::clone(text);
        }
        let mut can_cache = true;
        // Most texts are a single plain string.
        let only = match &node.kind {
            _ if !node.children.is_empty() => None,
            NodeKind::Text { content: Str::Shared(text), .. } if is_printable_ascii(text) => {
                Some(Rc::clone(text))
            }
            NodeKind::Text { content, .. } if is_printable_ascii(content) => Some(Rc::from(&**content)),
            _ => None,
        };
        let text: Rc<str> = only.unwrap_or_else(|| Rc::from(self.squash_uncached(node, &mut can_cache)));
        if can_cache {
            *node.squashed.borrow_mut() = Some((level, Rc::clone(&text)));
        }
        text
    }

    /// Clears `can_cache` when a custom transform is involved, which may return something else the
    /// next time.
    fn squash_uncached(&self, node: &Node, can_cache: &mut bool) -> String {
        let mut text = String::new();
        if let NodeKind::Text { content, .. } = &node.kind {
            text.push_str(content);
        }
        for &child in &node.children {
            let child = self.node(child);
            let props = match &child.kind {
                NodeKind::Raw(raw) => {
                    text.push_str(raw);
                    continue;
                }
                NodeKind::Text { .. } if child.is_hidden => continue,
                NodeKind::Text { props, .. } => props,
                NodeKind::Root | NodeKind::Box { .. } => continue,
            };
            let content = self.squash_uncached(child, can_cache);
            *can_cache &= !matches!(props, TextKind::Transform(Some(_)));
            if content.is_empty() || !props.has_effect() {
                text.push_str(&content);
                continue;
            }
            for (index, line) in content.split('\n').enumerate() {
                if index > 0 {
                    text.push('\n');
                }
                text.push_str(&props.apply(line, index));
            }
        }

        if is_printable_ascii(&text) {
            return text;
        }
        if text.contains("\r\n") {
            text = text.replace("\r\n", "\n");
        }
        if let Cow::Owned(sanitized) = sanitize_ansi(&text) {
            text = sanitized;
        }
        // The rest of the pipeline only knows the `ESC` form of these.
        for (c1, escape) in [('\u{9b}', "\x1b["), ('\u{9d}', "\x1b]"), ('\u{9c}', "\x1b\\")] {
            if text.contains(c1) {
                text = text.replace(c1, escape);
            }
        }
        // Tabs are expanded once all nested text is in place, so that they line up.
        let is_outermost = matches!(node.kind, NodeKind::Text { is_nested: false, .. });
        if is_outermost && text.contains('\t') {
            text = wrap_ansi(&text, f64::INFINITY, WrapMode::None);
        }
        text
    }
}
