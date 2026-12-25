//! Turns the syntax tree of `jsx!` into builder calls.

use std::cell::Cell;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Error, Expr, Lit, Path, Result, Stmt};

use crate::parse::{
    Attribute, Block, Element, For, If, Match, Node, Object, Otherwise, Root, Value, as_string,
    path_to_string,
};
use crate::props::{self, Builtin, Kind};

pub fn root(root: &Root) -> TokenStream {
    node(&root.0)
}

thread_local! {
    static IN_CONSTANT: Cell<bool> = const { Cell::new(false) };
}

/// An expression of type `Element`. Errors take the place of the part they are about, so that one
/// mistake doesn't hide the others.
fn node(node: &Node) -> TokenStream {
    // Everything inside of a constant is constant too, so only the outermost one is kept.
    if !IN_CONSTANT.get() && !matches!(node, Node::Empty) && is_constant(node) {
        IN_CONSTANT.set(true);
        let element = expand_node(node);
        IN_CONSTANT.set(false);
        return quote! {{
            static __ELEMENT: ::ink_tui::__private::Constant = ::ink_tui::__private::Constant::new();
            __ELEMENT.get(|| #element)
        }};
    }
    expand_node(node)
}

/// Whether a node is the same every time. It is only created once then, and rendering skips it like
/// any other element that didn't change.
fn is_constant(node: &Node) -> bool {
    match node {
        Node::Text(_) => true,
        Node::Fragment(nodes) => nodes.iter().all(is_constant),
        Node::Element(element) => {
            let is_builtin = element.name.get_ident().is_some_and(|name| {
                matches!(&*name.to_string(), "Box" | "Text" | "Newline" | "Spacer" | "Fragment")
            });
            let is_constant_value = |value: &Value| match value {
                Value::Flag | Value::Literal(_) => true,
                Value::Expr(expression) => is_literal(expression),
                Value::Node(_) | Value::Object(_) => false,
            };
            is_builtin
                && element.attributes.iter().all(|attribute| is_constant_value(&attribute.value))
                && element.children.iter().all(is_constant)
        }
        Node::Empty => true,
        Node::Expr(_) | Node::If(_) | Node::Match(_) | Node::For(_) => false,
    }
}

/// `1`, `-1` or `"text"`.
fn is_literal(expression: &Expr) -> bool {
    match expression {
        Expr::Lit(_) => true,
        Expr::Unary(unary) => matches!(unary.op, syn::UnOp::Neg(_)) && is_literal(&unary.expr),
        Expr::Group(group) => is_literal(&group.expr),
        _ => false,
    }
}

fn expand_node(node: &Node) -> TokenStream {
    match node {
        Node::Element(element) => expand_element(element).unwrap_or_else(Error::into_compile_error),
        Node::Fragment(nodes) => {
            let children = children(nodes);
            quote!(::ink_tui::Element::fragment(#children))
        }
        Node::Text(literal) => {
            let text = literal_text(literal);
            quote_spanned!(literal.span()=> ::ink_tui::__private::text(#text))
        }
        Node::Expr(expression) => {
            // Variables are only borrowed, so that they can be used again.
            let borrow = is_name(expression).then(|| quote!(&));
            quote_spanned!(expression.span()=> ::ink_tui::IntoElement::into_element(#borrow #expression))
        }
        Node::Empty => quote!(::ink_tui::Element::EMPTY),
        Node::If(condition) => expand_if(condition),
        Node::Match(Match { value, arms }) => {
            let arms = arms.iter().map(|arm| {
                let pattern = &arm.pattern;
                let guard = arm.guard.as_ref().map(|guard| quote!(if #guard));
                let body = block(&arm.body);
                quote!(#pattern #guard => { #body })
            });
            quote!(match #value { #(#arms)* })
        }
        Node::For(For { pattern, items, body }) => {
            let items =
                if is_name(items) { quote!(::core::clone::Clone::clone(&#items)) } else { quote!(#items) };
            let Block { statements, nodes } = body;
            let item = children(nodes);
            quote! {{
                #[allow(clippy::clone_on_copy)]
                let __source = ::core::iter::IntoIterator::into_iter(#items);
                let mut __items = ::ink_tui::__private::list_for(&__source);
                for #pattern in __source {
                    #(#statements)*
                    __items.push(#item);
                }
                ::ink_tui::IntoElement::into_element(__items)
            }}
        }
    }
}

fn literal_text(literal: &Lit) -> String {
    match literal {
        Lit::Str(text) => text.value(),
        Lit::Char(c) => c.value().to_string(),
        Lit::Int(number) => number.base10_digits().to_owned(),
        Lit::Float(number) => number.base10_digits().to_owned(),
        _ => String::new(),
    }
}

/// A child of `<Text>` or `<Transform>`, where strings and numbers need no element of their own.
fn text_child(child: &Node) -> TokenStream {
    match child {
        Node::Text(literal) => {
            let text = literal_text(literal);
            quote_spanned!(literal.span()=> .child(#text))
        }
        Node::Expr(expression) => {
            let borrow = is_name(expression).then(|| quote!(&));
            quote_spanned!(expression.span()=> .child(#borrow #expression))
        }
        _ => {
            let child = node(child);
            quote!(.child(#child))
        }
    }
}

fn expand_if(If { condition, then, otherwise }: &If) -> TokenStream {
    let then = block(then);
    let otherwise = match otherwise.as_deref() {
        Some(Otherwise::If(condition)) => expand_if(condition),
        Some(Otherwise::Block(body)) => {
            let body = block(body);
            quote!({ #body })
        }
        None => quote!({ ::ink_tui::Element::EMPTY }),
    };
    quote!(if #condition { #then } else #otherwise)
}

fn block(Block { statements, nodes }: &Block) -> TokenStream {
    let nodes = children(nodes);
    quote!(#(#statements)* #nodes)
}

/// Several nodes as one element. A single one stays as it is.
fn children(nodes: &[Node]) -> TokenStream {
    let nodes: Vec<TokenStream> = nodes.iter().filter(|n| !matches!(n, Node::Empty)).map(node).collect();
    match &nodes[..] {
        [] => quote!(::ink_tui::Element::EMPTY),
        [node] => node.clone(),
        nodes => quote!(::ink_tui::__private::children([#(#nodes),*])),
    }
}

/// `name`, `self.name` or `user.name`, but not a call or a constant.
fn is_name(expression: &Expr) -> bool {
    match expression {
        Expr::Path(path) => path.qself.is_none() && path.path.get_ident().is_some(),
        Expr::Field(field) => is_name(&field.base),
        Expr::Group(group) => is_name(&group.expr),
        _ => false,
    }
}

fn is_closure(expression: &Expr) -> bool {
    match expression {
        Expr::Closure(_) => true,
        Expr::Group(group) => is_closure(&group.expr),
        Expr::Paren(paren) => is_closure(&paren.expr),
        _ => false,
    }
}

/// The only child, if it is a closure: `<Static items={items}>{|item, index| ...}</Static>`.
fn render_prop(nodes: &[Node]) -> Option<&Expr> {
    let mut nodes = nodes.iter().filter(|node| !matches!(node, Node::Empty));
    match (nodes.next(), nodes.next()) {
        (Some(Node::Expr(expression)), None) if is_closure(expression) => Some(expression),
        _ => None,
    }
}

fn expand_element(element: &Element) -> Result<TokenStream> {
    let mut key = None;
    let mut attributes = Vec::with_capacity(element.attributes.len());
    for attribute in &element.attributes {
        if attribute.name == "key" {
            key = Some(match &attribute.value {
                Value::Literal(literal) => quote!(.with_key(#literal)),
                Value::Expr(expression) => quote!(.with_key(&#expression)),
                _ => return Err(Error::new(attribute.span, "`key` needs a value: `key={item.id}`")),
            });
        } else {
            attributes.push(attribute);
        }
    }

    let name = element.name.get_ident();
    let expanded = match name {
        Some(name) if is_context(name) => expand_provider(element, &attributes)?,
        Some(name) => match props::builtin_component(&name.to_string()) {
            Some(builtin) => expand_builtin(builtin, element, &attributes)?,
            None => expand_component(element, &attributes)?,
        },
        None => expand_component(element, &attributes)?,
    };
    Ok(quote!(#expanded #key))
}

/// Contexts are statics, whose names are in capitals.
fn is_context(name: &Ident) -> bool {
    let name = name.to_string();
    name.len() > 1 && name.chars().all(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_')
}

fn expand_provider(element: &Element, attributes: &[&Attribute]) -> Result<TokenStream> {
    let context = &element.name;
    let mut value = None;
    for attribute in attributes {
        if attribute.name != "value" {
            let message = format!("a context only has the prop `value`, not `{}`", attribute.name);
            return Err(Error::new(attribute.span, message));
        }
        value = Some(plain_value(attribute)?);
    }
    let Some(value) = value else {
        let name = path_to_string(context);
        return Err(Error::new(context.span(), format!("a context needs a value: `<{name} value={{...}}>`")));
    };
    let children = children(&element.children);
    Ok(quote_spanned!(context.span()=> #context.provider(#value, #children)))
}

/// The value of a prop whose type isn't known to the macro. Variables are cloned, so that they can
/// be used again.
fn plain_value(attribute: &Attribute) -> Result<TokenStream> {
    Ok(match &attribute.value {
        Value::Flag => quote!(true),
        Value::Literal(literal) => quote!(#literal),
        Value::Expr(expression) => cloned(expression),
        Value::Node(value) => node(value),
        Value::Object(object) => {
            return Err(Error::new(object.span, "objects only work for props of built-in components"));
        }
    })
}

/// Called as a method, so that references give an owned value.
fn cloned(expression: &Expr) -> TokenStream {
    if is_name(expression) {
        quote_spanned!(expression.span()=> {
            use ::ink_tui::__private::ToProp as _;
            #expression.to_prop()
        })
    } else {
        quote!(#expression)
    }
}

// ── Components of other crates and the app itself ────────────────────

fn expand_component(element: &Element, attributes: &[&Attribute]) -> Result<TokenStream> {
    let name = &element.name;
    let mut calls = Vec::with_capacity(attributes.len() + 1);
    for attribute in attributes {
        let is_function = matches!(&attribute.value, Value::Expr(expression) if is_closure(expression));
        // Closures go to a method that tells them their argument types.
        let method = component_method(&attribute.name, attribute.span, is_function);
        let is_handler =
            attribute.name.starts_with("on") && attribute.name[2..].starts_with(char::is_uppercase);
        let value = match &attribute.value {
            Value::Expr(expression) if is_function || is_handler => quote!(#expression),
            _ => plain_value(attribute)?,
        };
        calls.push(quote_spanned!(attribute.span=> .#method(#value)));
    }
    if let Some(function) = render_prop(&element.children) {
        calls.push(quote_spanned!(function.span()=> .children(#function)));
    } else if element.children.iter().any(|node| !matches!(node, Node::Empty)) {
        let children = children(&element.children);
        calls.push(quote_spanned!(name.span()=> .__children(#children)));
    }
    Ok(quote_spanned! {name.span()=>
        ::ink_tui::Element::component(#name::builder() #(#calls)* .build())
    })
}

fn component_method(name: &str, span: proc_macro2::Span, is_function: bool) -> Ident {
    let method = props::method(name, span);
    if is_function { method } else { format_ident!("__{}", props::to_snake_case(name), span = span) }
}

// ── Built-in components ──────────────────────────────────────────────

fn expand_builtin(builtin: &Builtin, element: &Element, attributes: &[&Attribute]) -> Result<TokenStream> {
    let name = &element.name;
    let mut errors: Option<Error> = None;
    let mut calls = Vec::with_capacity(attributes.len() + element.children.len());
    for attribute in attributes {
        let call = builtin.prop(&attribute.name, attribute.span).and_then(|prop| {
            let method = props::method(prop.name, attribute.span);
            let value = builtin_value(attribute, prop.kind)?;
            Ok(quote_spanned!(attribute.span=> .#method(#value)))
        });
        match call {
            Ok(call) => calls.push(call),
            Err(error) => match &mut errors {
                Some(errors) => errors.combine(error),
                None => errors = Some(error),
            },
        }
    }
    if let Some(errors) = errors {
        return Err(errors);
    }

    if matches!(builtin.name, "Newline" | "Spacer") && !element.children.is_empty() {
        let message = format!("`<{0}>` has no children; write `<{0} />`", builtin.name);
        return Err(Error::new(name.span(), message));
    }
    match render_prop(&element.children) {
        Some(function) => calls.push(quote_spanned!(function.span()=> .children(#function))),
        None if builtin.name == "Static" => {
            return Err(Error::new(
                name.span(),
                "`<Static>` needs a function that renders an item: \
                 `<Static items={items}>{|item, index| jsx! { ... }}</Static>`",
            ));
        }
        None => {
            let is_text = matches!(builtin.name, "Text" | "Transform");
            for child in element.children.iter().filter(|child| !matches!(child, Node::Empty)) {
                calls.push(if is_text {
                    text_child(child)
                } else {
                    let child = node(child);
                    quote!(.child(#child))
                });
            }
        }
    }
    let path: Path = syn::parse_quote_spanned!(name.span()=> ::ink_tui::#name);
    Ok(quote!(::ink_tui::IntoElement::into_element(#path::new() #(#calls)*)))
}

fn builtin_value(attribute: &Attribute, kind: Kind) -> Result<TokenStream> {
    let name = &attribute.name;
    match &attribute.value {
        Value::Flag if matches!(kind, Kind::Bool) => Ok(quote!(true)),
        Value::Flag => Err(Error::new(attribute.span, format!("`{name}` needs a value"))),
        Value::Literal(literal) => match as_string(literal) {
            Some(string) => props::convert_string(name, kind, string),
            None => Ok(quote!(#literal)),
        },
        Value::Node(value) if matches!(kind, Kind::Element) => Ok(node(value)),
        Value::Node(_) => Err(Error::new(attribute.span, format!("`{name}` can't be an element"))),
        Value::Object(object) => convert_object(name, kind, object),
        Value::Expr(expression) => {
            if let Expr::Lit(literal) = expression
                && let Some(string) = as_string(&literal.lit)
            {
                return props::convert_string(name, kind, string);
            }
            check_strings(name, kind, expression)?;
            Ok(match kind {
                Kind::Function | Kind::Value | Kind::Number | Kind::Length | Kind::Bool => {
                    quote!(#expression)
                }
                _ => cloned(expression),
            })
        }
    }
}

/// Check the strings an expression can result in, as in `color={if ok { "green" } else { "red" }}`.
/// They stay strings, because other branches may have variables.
fn check_strings(name: &str, kind: Kind, expression: &Expr) -> Result<()> {
    if !matches!(kind, Kind::Color | Kind::Border | Kind::Keyword(..) | Kind::Role | Kind::Length) {
        return Ok(());
    }
    let check_block = |block: &syn::Block| match block.stmts.last() {
        Some(Stmt::Expr(last, None)) => check_strings(name, kind, last),
        _ => Ok(()),
    };
    match expression {
        Expr::Lit(literal) => match as_string(&literal.lit) {
            Some(string) => props::convert_string(name, kind, string).map(drop),
            None => Ok(()),
        },
        Expr::If(condition) => {
            check_block(&condition.then_branch)?;
            condition
                .else_branch
                .as_ref()
                .map_or(Ok(()), |(_, otherwise)| check_strings(name, kind, otherwise))
        }
        Expr::Match(value) => value.arms.iter().try_for_each(|arm| check_strings(name, kind, &arm.body)),
        Expr::Block(block) => check_block(&block.block),
        Expr::Paren(paren) => check_strings(name, kind, &paren.expr),
        Expr::Group(group) => check_strings(name, kind, &group.expr),
        // `Some("red")`
        Expr::Call(call) if matches!(&*call.func, Expr::Path(path) if path.path.is_ident("Some")) => {
            call.args.iter().try_for_each(|argument| check_strings(name, kind, argument))
        }
        _ => Ok(()),
    }
}

const BORDER_PARTS: [&str; 8] =
    ["topLeft", "top", "topRight", "right", "bottomRight", "bottom", "bottomLeft", "left"];
const STATES: [&str; 9] = [
    "busy",
    "checked",
    "disabled",
    "expanded",
    "multiline",
    "multiselectable",
    "readonly",
    "required",
    "selected",
];

fn convert_object(name: &str, kind: Kind, object: &Object) -> Result<TokenStream> {
    let field = |field: &Ident, known: &[&'static str]| {
        let field_name = field.to_string();
        if known.contains(&&*field_name) {
            // Not at the user's place, where linters would suggest a shorter way to write it.
            return Ok(props::method(&field_name, Span::mixed_site()));
        }
        let mut message = format!("`{name}` has no `{field_name}`");
        if let Some(suggestion) = crate::suggest::closest(&field_name, known.iter().copied()) {
            message += &format!("; did you mean `{suggestion}`?");
        }
        Err(Error::new(field.span(), message))
    };
    match kind {
        Kind::Border => {
            let mut parts = Vec::new();
            for (part, value) in &object.fields {
                let method = field(part, &BORDER_PARTS)?;
                parts.push(quote!(#method: #value));
            }
            let missing: Vec<&str> = BORDER_PARTS
                .into_iter()
                .filter(|part| !object.fields.iter().any(|(name, _)| name == part))
                .collect();
            if !missing.is_empty() {
                let message = format!("a custom border also needs: {}", missing.join(", "));
                return Err(Error::new(object.span, message));
            }
            Ok(quote!(::ink_tui::style::BorderChars { #(#parts),* }))
        }
        Kind::AriaState => {
            let mut states = Vec::new();
            for (state, value) in &object.fields {
                let method = field(state, &STATES)?;
                states.push(quote!(#method: #value));
            }
            Ok(quote!(::ink_tui::AriaState { #(#states,)* ..::core::default::Default::default() }))
        }
        Kind::Style => {
            let mut calls = Vec::new();
            for (property, value) in &object.fields {
                let property_name = property.to_string();
                let prop = props::style_prop(&property_name, property.span())?;
                let method = props::method(prop.name, property.span());
                let attribute = Attribute {
                    name: property_name,
                    span: property.span(),
                    value: Value::Expr(value.clone()),
                };
                let value = builtin_value(&attribute, prop.kind)?;
                calls.push(quote!(.#method(#value)));
            }
            Ok(quote!(::ink_tui::style::BoxStyle::new() #(#calls)*))
        }
        _ => Err(Error::new(object.span, format!("`{name}` can't be an object"))),
    }
}
