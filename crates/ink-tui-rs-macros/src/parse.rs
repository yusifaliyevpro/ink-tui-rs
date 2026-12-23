//! The syntax tree of `jsx!`.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::ext::IdentExt;
use syn::parse::discouraged::Speculative;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Error, Expr, Ident, Lit, LitStr, Pat, Path, Result, Stmt, Token, braced, parse_quote, token};

pub struct Root(pub Node);

pub enum Node {
    Element(Element),
    Fragment(Vec<Node>),
    Text(Lit),
    Expr(Expr),
    /// `{}` or a comment in braces.
    Empty,
    If(If),
    Match(Match),
    For(For),
}

pub struct Element {
    pub name: Path,
    pub attributes: Vec<Attribute>,
    pub children: Vec<Node>,
}

pub struct Attribute {
    /// As written, so with dashes in `aria-label`.
    pub name: String,
    pub span: Span,
    pub value: Value,
}

pub enum Value {
    /// `<Text bold>`
    Flag,
    Literal(Lit),
    Expr(Expr),
    /// `fallback={<Text>"Loading"</Text>}`
    Node(std::boxed::Box<Node>),
    /// `{{ topLeft: "+" }}`
    Object(Object),
}

pub struct Object {
    pub span: Span,
    pub fields: Vec<(Ident, Expr)>,
}

/// What `if`, `for` and `match` contain.
#[derive(Default)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub nodes: Vec<Node>,
}

pub struct If {
    pub condition: Expr,
    pub then: Block,
    pub otherwise: Option<std::boxed::Box<Otherwise>>,
}

pub enum Otherwise {
    If(If),
    Block(Block),
}

pub struct Match {
    pub value: Expr,
    pub arms: Vec<Arm>,
}

pub struct Arm {
    pub pattern: Pat,
    pub guard: Option<Expr>,
    pub body: Block,
}

pub struct For {
    pub pattern: Pat,
    pub items: Expr,
    pub body: Block,
}

impl Parse for Root {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        if input.is_empty() {
            return Ok(Self(Node::Empty));
        }
        let node = input.parse()?;
        if !input.is_empty() {
            return Err(input.error("only one element is possible here; wrap several in `<>...</>`"));
        }
        Ok(Self(node))
    }
}

impl Parse for Node {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let lookahead = input.lookahead1();
        if lookahead.peek(Token![<]) {
            return parse_tag(input);
        }
        if lookahead.peek(Lit) {
            return parse_text(input).map(Self::Text);
        }
        if lookahead.peek(token::Brace) {
            return parse_braces(input);
        }
        if lookahead.peek(Token![if]) {
            return input.parse().map(Self::If);
        }
        if lookahead.peek(Token![match]) {
            return input.parse().map(Self::Match);
        }
        if lookahead.peek(Token![for]) {
            return input.parse().map(Self::For);
        }
        if input.peek(Ident::peek_any) {
            return Err(unquoted_text(input));
        }
        Err(lookahead.error())
    }
}

fn parse_text(input: ParseStream<'_>) -> Result<Lit> {
    let literal: Lit = input.parse()?;
    match literal {
        Lit::Str(_) | Lit::Int(_) | Lit::Float(_) | Lit::Char(_) => Ok(literal),
        _ => Err(Error::new(literal.span(), "expected text in quotes")),
    }
}

/// `<Text>Hello world</Text>`, as one would write it in JSX.
fn unquoted_text(input: ParseStream<'_>) -> Error {
    let span = input.span();
    let mut words = Vec::new();
    let fork = input.fork();
    while !fork.is_empty() && !fork.peek(Token![<]) && !fork.peek(token::Brace) && !fork.peek(Lit) {
        match fork.parse::<TokenTree>() {
            Ok(token) => words.push(token.to_string()),
            Err(_) => break,
        }
    }
    let mut text = String::new();
    for word in words {
        let is_punctuation = word.chars().all(|c| c.is_ascii_punctuation());
        if !text.is_empty() && !is_punctuation {
            text.push(' ');
        }
        text.push_str(&word);
    }
    Error::new(span, format!("text has to be in quotes: \"{text}\""))
}

fn parse_tag(input: ParseStream<'_>) -> Result<Node> {
    let open: Token![<] = input.parse()?;
    if input.peek(Token![/]) {
        return Err(input.error("closing tag without an opening tag"));
    }
    if input.parse::<Option<Token![>]>>()?.is_some() {
        let children = parse_children(input, "", open.span())?;
        return Ok(Node::Fragment(children));
    }

    let name = input.call(Path::parse_mod_style)?;
    let display_name = path_to_string(&name);
    let last = &name.segments.last().expect("a path has at least one segment").ident;
    if last.to_string().starts_with(|c: char| c.is_lowercase()) {
        return Err(Error::new(
            last.span(),
            format!("`<{display_name}>` is not a component; component names start with a capital letter"),
        ));
    }

    let mut attributes: Vec<Attribute> = Vec::new();
    while !input.peek(Token![>]) && !input.peek(Token![/]) {
        if input.is_empty() {
            return Err(Error::new(open.span(), format!("the tag `<{display_name}` is not closed")));
        }
        let attribute: Attribute = input.parse()?;
        if attributes.iter().any(|other| other.name == attribute.name) {
            return Err(Error::new(attribute.span, format!("`{}` is set twice", attribute.name)));
        }
        attributes.push(attribute);
    }
    let children = if input.parse::<Option<Token![/]>>()?.is_some() {
        input.parse::<Token![>]>()?;
        Vec::new()
    } else {
        input.parse::<Token![>]>()?;
        parse_children(input, &display_name, name.span())?
    };
    Ok(Node::Element(Element { name, attributes, children }))
}

/// Everything up to and including the closing tag.
fn parse_children(input: ParseStream<'_>, name: &str, open: Span) -> Result<Vec<Node>> {
    let mut children = Vec::new();
    loop {
        if input.is_empty() {
            return Err(Error::new(open, format!("`<{name}>` has no closing tag `</{name}>`")));
        }
        if input.peek(Token![<]) && input.peek2(Token![/]) {
            input.parse::<Token![<]>()?;
            input.parse::<Token![/]>()?;
            let (closing, span) = if input.peek(Token![>]) {
                (String::new(), input.span())
            } else {
                let path = input.call(Path::parse_mod_style)?;
                (path_to_string(&path), path.span())
            };
            input.parse::<Token![>]>()?;
            if closing != name {
                return Err(Error::new(span, format!("expected `</{name}>` to close `<{name}>`")));
            }
            return Ok(children);
        }
        children.push(input.parse()?);
    }
}

pub fn path_to_string(path: &Path) -> String {
    path.to_token_stream().to_string().replace(' ', "")
}

impl Parse for Attribute {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        if input.peek(token::Brace) {
            return Err(input.error("props can't be spread; pass them one by one"));
        }
        let first = input.call(Ident::parse_any)?;
        let span = first.span();
        let mut name = first.unraw().to_string();
        while input.parse::<Option<Token![-]>>()?.is_some() {
            let part = input.call(Ident::parse_any)?;
            name = format!("{name}-{}", part.unraw());
        }
        if input.parse::<Option<Token![=]>>()?.is_none() {
            return Ok(Self { name, span, value: Value::Flag });
        }

        if input.peek(Lit) {
            let literal: Lit = input.parse()?;
            if !matches!(literal, Lit::Str(_)) {
                let message =
                    format!("this value has to be in braces: `{name}={{{}}}`", literal.to_token_stream());
                return Err(Error::new(literal.span(), message));
            }
            return Ok(Self { name, span, value: Value::Literal(literal) });
        }
        if !input.peek(token::Brace) {
            return Err(input.error(format!("expected a value: `{name}=\"...\"` or `{name}={{...}}`")));
        }
        let content;
        let braces = braced!(content in input);
        if content.is_empty() {
            return Err(Error::new(braces.span.join(), format!("`{name}` has no value")));
        }
        if content.peek(token::Brace)
            && let Some(object) = parse_object(&content, name == "aria-state")?
        {
            return Ok(Self { name, span, value: Value::Object(object) });
        }
        let value = match parse_nested(&content)? {
            Some(node) => Value::Node(std::boxed::Box::new(node)),
            None => Value::Expr(parse_expression(&content)?),
        };
        Ok(Self { name, span, value })
    }
}

/// `{ name: value, ... }`, or `None` if the braces hold something else. `{name}` is only an object
/// where a block makes no sense.
fn parse_object(input: ParseStream<'_>, allows_shorthand: bool) -> Result<Option<Object>> {
    let fork = input.fork();
    let content;
    let braces = braced!(content in fork);
    let is_object = fork.is_empty()
        && (content.is_empty()
            || allows_shorthand
            || (content.peek(Ident::peek_any) && content.peek2(Token![:]) && !content.peek2(Token![::])));
    if !is_object {
        return Ok(None);
    }
    let fields = Punctuated::<Field, Token![,]>::parse_terminated(&content)?;
    input.advance_to(&fork);
    Ok(Some(Object { span: braces.span.join(), fields: fields.into_iter().map(|f| (f.0, f.1)).collect() }))
}

struct Field(Ident, Expr);

impl Parse for Field {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let name = input.call(Ident::parse_any)?;
        if input.is_empty() || input.peek(Token![,]) {
            let value = parse_quote!(#name);
            return Ok(Self(name, value));
        }
        input.parse::<Token![:]>()?;
        Ok(Self(name, input.parse()?))
    }
}

fn parse_braces(input: ParseStream<'_>) -> Result<Node> {
    let content;
    braced!(content in input);
    if content.is_empty() {
        return Ok(Node::Empty);
    }
    match parse_nested(&content)? {
        Some(node) => Ok(node),
        None => parse_expression(&content).map(Node::Expr),
    }
}

/// An element in braces. Rust expressions can start with `<` too, as in `<T as Trait>::NAME`.
fn parse_nested(input: ParseStream<'_>) -> Result<Option<Node>> {
    let is_expression = |input: ParseStream<'_>| input.parse::<Expr>().is_ok() && input.is_empty();
    if !input.peek(Token![<]) || is_expression(&input.fork()) {
        return Ok(None);
    }
    let node = input.parse()?;
    if input.is_empty() { Ok(Some(node)) } else { Err(input.error("expected `}`")) }
}

/// Parse all of `input` as an expression, and recognize JSX habits that aren't valid in Rust.
fn parse_expression(input: ParseStream<'_>) -> Result<Expr> {
    let tokens: TokenStream = input.fork().parse()?;
    let result = input.parse::<Expr>().and_then(|expression| {
        if input.is_empty() { Ok(expression) } else { Err(input.error("expected `}`")) }
    });
    result.map_err(|error| {
        // The rest has to be consumed, or its error would hide this one.
        let _ = input.parse::<TokenStream>();
        habit(tokens).unwrap_or(error)
    })
}

fn habit(tokens: TokenStream) -> Option<Error> {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let is_punct = |i: usize, c: char| matches!(tokens.get(i), Some(TokenTree::Punct(p)) if p.as_char() == c);
    let starts_tag = |i: usize| {
        is_punct(i, '<')
            && (is_punct(i + 1, '>')
                || matches!(tokens.get(i + 1), Some(TokenTree::Ident(name))
                    if name.to_string().starts_with(|c: char| c.is_uppercase())))
    };
    for i in 0..tokens.len() {
        if is_punct(i, '&') && is_punct(i + 1, '&') && starts_tag(i + 2) {
            return Some(Error::new(
                tokens[i].span(),
                "`&&` can't be used to render something; write `if condition { <...> }` without the braces around it",
            ));
        }
        if is_punct(i, '?') && starts_tag(i + 1) {
            return Some(Error::new(
                tokens[i].span(),
                "Rust has no `?:`; write `if condition { <...> } else { <...> }` without the braces around it",
            ));
        }
        if let (TokenTree::Ident(name), Some(TokenTree::Group(arguments))) = (&tokens[i], tokens.get(i + 1))
            && name == "map"
            && habit_in_closure(arguments.stream())
        {
            return Some(Error::new(
                name.span(),
                "write `for item in items { <...> }` without the braces around it, or use `jsx!` inside of `map`",
            ));
        }
    }
    None
}

fn habit_in_closure(arguments: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = arguments.into_iter().collect();
    tokens.windows(3).any(|window| {
        matches!(&window[0], TokenTree::Punct(p) if p.as_char() == '|')
            && matches!(&window[1], TokenTree::Punct(p) if p.as_char() == '<')
            && matches!(&window[2], TokenTree::Ident(_))
    })
}

impl Parse for Block {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let content;
        braced!(content in input);
        let mut block = Self::default();
        while content.peek(Token![let]) {
            block.statements.push(content.parse()?);
        }
        while !content.is_empty() {
            block.nodes.push(content.parse()?);
        }
        Ok(block)
    }
}

impl Parse for If {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        input.parse::<Token![if]>()?;
        let condition = Expr::parse_without_eager_brace(input)?;
        let then = input.parse()?;
        let otherwise = if input.parse::<Option<Token![else]>>()?.is_none() {
            None
        } else if input.peek(Token![if]) {
            Some(std::boxed::Box::new(Otherwise::If(input.parse()?)))
        } else {
            Some(std::boxed::Box::new(Otherwise::Block(input.parse()?)))
        };
        Ok(Self { condition, then, otherwise })
    }
}

impl Parse for Match {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        input.parse::<Token![match]>()?;
        let value = Expr::parse_without_eager_brace(input)?;
        let content;
        braced!(content in input);
        let mut arms = Vec::new();
        while !content.is_empty() {
            arms.push(content.parse()?);
        }
        Ok(Self { value, arms })
    }
}

impl Parse for Arm {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let pattern = Pat::parse_multi_with_leading_vert(input)?;
        let guard = match input.parse::<Option<Token![if]>>()? {
            Some(_) => Some(input.parse()?),
            None => None,
        };
        input.parse::<Token![=>]>()?;
        let body = if input.peek(token::Brace) {
            input.parse()?
        } else {
            let is_node = input.peek(Token![<]) || input.peek(Lit);
            let node = if is_node { input.parse()? } else { Node::Expr(input.parse()?) };
            Block { statements: Vec::new(), nodes: vec![node] }
        };
        input.parse::<Option<Token![,]>>()?;
        Ok(Self { pattern, guard, body })
    }
}

impl Parse for For {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        input.parse::<Token![for]>()?;
        let pattern = Pat::parse_multi_with_leading_vert(input)?;
        input.parse::<Token![in]>()?;
        let items = Expr::parse_without_eager_brace(input)?;
        Ok(Self { pattern, items, body: input.parse()? })
    }
}

/// The string of a literal, if it is one.
pub fn as_string(literal: &Lit) -> Option<&LitStr> {
    match literal {
        Lit::Str(string) => Some(string),
        _ => None,
    }
}
