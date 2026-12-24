//! The macros of `ink-tui-rs`: [`jsx!`] and [`component`]. Use them through that crate.

#![warn(missing_docs)]

mod component;
mod expand;
mod parse;
mod props;
mod suggest;

use proc_macro::TokenStream;

/// Write UI like in Ink.
///
/// ```
/// use ink_tui::prelude::*;
///
/// let name = "Ink";
/// let items = ["one", "two"];
/// let element = jsx! {
///     <Box flexDirection="column" padding={1}>
///         <Text color="green" bold>"Hello, " {name} "!"</Text>
///         if items.is_empty() {
///             <Text dimColor>"Nothing here"</Text>
///         } else {
///             for item in items {
///                 <Text key={item}>"- " {item}</Text>
///             }
///         }
///     </Box>
/// };
/// ```
///
/// Differences from JSX:
///
/// - Text is written in quotes.
/// - `if`, `if let`, `match` and `for` are used directly instead of `&&`, `?:` and `map`. Their
///   blocks may start with `let` statements.
/// - Strings for props such as `flexDirection` and `color` are checked at compile time.
/// - A context is provided by using its name as a tag: `<THEME value="dark">...</THEME>`.
///
/// Built-in components are always found, so they don't need to be imported. `<Box>` therefore works
/// even though `Box` outside of the macro is the standard library's.
#[proc_macro]
pub fn jsx(input: TokenStream) -> TokenStream {
    match syn::parse::<parse::Root>(input) {
        Ok(root) => expand::root(&root).into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Turn a function into a component.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Greeting(name: String, #[prop(default = 1)] times: usize, excited: bool) -> Element {
///     let mark = if excited { "!" } else { "." };
///     jsx! { <Text>{format!("Hello, {name}{mark}").repeat(times)}</Text> }
/// }
///
/// let element = jsx! { <Greeting name="Ink" excited /> };
/// ```
///
/// The parameters are the component's props:
///
/// - `Option<T>`, `bool` and `children: Children` may be left out, and so may props with
///   `#[prop(default)]` or `#[prop(default = value)]`. All others are required.
/// - Props are passed in camelCase, so `max_width` becomes `maxWidth`.
/// - Functions are declared as `Callback<fn(String, usize)>` and take closures.
/// - Every prop has to be `Clone`, because the function gets its own copy on each render.
///
/// The function returns an `Element`, or a `Result<Element>` to be able to use `?`.
///
/// `#[component(memo)]` skips rendering while all props are equal, like React's `memo`.
#[proc_macro_attribute]
pub fn component(args: TokenStream, item: TokenStream) -> TokenStream {
    component::expand(args.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}
