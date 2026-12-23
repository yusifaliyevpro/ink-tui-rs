//! `#[component]`: turns a function into a struct with the props, a builder for it, and an
//! implementation of `Component` that runs the function.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    Attribute, Error, Expr, FnArg, GenericArgument, Ident, ItemFn, Pat, PathArguments, Result, ReturnType,
    Token, Type, TypeFnPtr, parse_quote,
};

/// How a prop is passed and stored.
enum Kind {
    /// Exactly the declared type.
    Plain,
    /// Anything that converts into the declared type, such as `&str` for `String`.
    Convertible,
    /// Anything that can be rendered.
    Element,
    Callback(std::boxed::Box<TypeFnPtr>),
}

struct Prop {
    name: Ident,
    ty: Type,
    /// The type inside of `Option`, or the declared type itself.
    inner: Type,
    is_option: bool,
    is_mutable: bool,
    kind: Kind,
    default: Option<TokenStream>,
    docs: Vec<Attribute>,
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let is_memo = match args.to_string().as_str() {
        "" => false,
        "memo" => true,
        other => {
            let message = format!("`#[component({other})]` is not supported; only `#[component(memo)]` is");
            return Err(Error::new(args.span(), message));
        }
    };
    let function: ItemFn = syn::parse2(item)?;
    let signature = &function.sig;
    for (is_used, span, what) in [
        (signature.asyncness.is_some(), signature.asyncness.span(), "async"),
        (signature.constness.is_some(), signature.constness.span(), "const"),
    ] {
        if is_used {
            let hint = if what == "async" { "; load data in `use_effect` or with a `Resource`" } else { "" };
            return Err(Error::new(span, format!("components can't be `{what}`{hint}")));
        }
    }
    if let ReturnType::Default = signature.output {
        return Err(Error::new(signature.ident.span(), "components return `Element` or `Result<Element>`"));
    }

    let props = signature.inputs.iter().map(parse_prop).collect::<Result<Vec<_>>>()?;
    let name = &signature.ident;
    let visibility = &function.vis;
    let attributes = &function.attrs;
    let (impl_generics, type_generics, where_clause) = signature.generics.split_for_impl();
    let generics = &signature.generics;

    let fields = props.iter().map(|prop| {
        let (name, ty) = (&prop.name, prop.stored_type());
        quote!(#name: #ty)
    });
    let locals = props.iter().map(Prop::local);
    let is_unchanged = is_memo.then(|| {
        let comparisons = props.iter().map(|prop| {
            let name = &prop.name;
            quote_spanned!(name.span()=> self.#name == next.#name)
        });
        quote! {
            fn is_unchanged(&self, next: &Self) -> bool {
                true #(&& #comparisons)*
            }
        }
    });
    let output = &signature.output;
    let body = &function.block;
    let builder = builder(name, &props, generics);

    Ok(quote! {
        #(#attributes)*
        #[allow(non_camel_case_types, non_snake_case)]
        #visibility struct #name #generics #where_clause {
            #(#fields,)*
        }

        const _: () = {
            impl #impl_generics ::ink_tui::Component for #name #type_generics #where_clause {
                fn render(&self) -> ::ink_tui::Result<::ink_tui::Element> {
                    #(#locals)*
                    // A function of its own, so that `return` and `?` work as they do in the source.
                    #[allow(clippy::redundant_closure_call)]
                    let __output = (move || #output #body)();
                    ::ink_tui::IntoRender::into_render(__output)
                }

                #is_unchanged
            }

            #builder
        };
    })
}

fn parse_prop(input: &FnArg) -> Result<Prop> {
    let FnArg::Typed(input) = input else {
        return Err(Error::new(input.span(), "components are plain functions and have no `self`"));
    };
    let Pat::Ident(pattern) = &*input.pat else {
        return Err(Error::new(
            input.pat.span(),
            "give the prop a name; it can be taken apart in the function",
        ));
    };
    if let Type::Reference(reference) = &*input.ty
        && reference.lifetime.as_ref().is_none_or(|lifetime| lifetime.ident != "static")
    {
        let message =
            "props can't be borrowed; use an owned type such as `String`, `Vec<T>` or `Rc<T>`, or `&'static`";
        return Err(Error::new(reference.span(), message));
    }

    let mut default = None;
    let mut docs = Vec::new();
    for attribute in &input.attrs {
        if attribute.path().is_ident("doc") {
            docs.push(attribute.clone());
        } else if attribute.path().is_ident("prop") {
            attribute.parse_nested_meta(|meta| {
                if !meta.path.is_ident("default") {
                    return Err(meta.error("expected `#[prop(default)]` or `#[prop(default = value)]`"));
                }
                default = Some(if meta.input.peek(Token![=]) {
                    let value: Expr = meta.value()?.parse()?;
                    quote!(#value)
                } else {
                    quote!(::core::default::Default::default())
                });
                Ok(())
            })?;
        } else {
            return Err(Error::new(
                attribute.span(),
                "only `#[prop(...)]` and doc comments are possible here",
            ));
        }
    }

    let ty = (*input.ty).clone();
    let option = type_argument(&ty, "Option");
    let is_option = option.is_some();
    let inner = option.unwrap_or_else(|| ty.clone());
    let kind = kind_of(&inner)?;
    let is_implied = is_option || last_segment(&ty).is_some_and(|name| name == "bool" || name == "Children");
    if default.is_none() && is_implied {
        default = Some(quote!(::core::default::Default::default()));
    }
    Ok(Prop {
        name: pattern.ident.clone(),
        ty,
        inner,
        is_option,
        is_mutable: pattern.mutability.is_some(),
        kind,
        default,
        docs,
    })
}

fn last_segment(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
        Type::Group(group) => last_segment(&group.elem),
        _ => None,
    }
}

/// `T` for a type like `Option<T>`.
fn type_argument(ty: &Type, wrapper: &str) -> Option<Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last().filter(|segment| segment.ident == wrapper)?;
    match &segment.arguments {
        PathArguments::AngleBracketed(arguments) => {
            arguments.args.iter().find_map(|argument| match argument {
                GenericArgument::Type(ty) => Some(ty.clone()),
                _ => None,
            })
        }
        _ => None,
    }
}

fn kind_of(ty: &Type) -> Result<Kind> {
    let is_shared_text = |wrapper| {
        type_argument(ty, wrapper).is_some_and(|inner| last_segment(&inner).as_deref() == Some("str"))
    };
    Ok(match last_segment(ty).as_deref() {
        Some("Callback") => match type_argument(ty, "Callback") {
            Some(Type::FnPtr(signature)) => Kind::Callback(std::boxed::Box::new(signature)),
            None => Kind::Callback(std::boxed::Box::new(parse_quote!(fn()))),
            Some(_) => {
                return Err(Error::new(
                    ty.span(),
                    "write the function's signature: `Callback<fn(String) -> bool>`",
                ));
            }
        },
        Some("Element" | "Children") => Kind::Element,
        Some("String" | "PathBuf" | "Color" | "Cow") => Kind::Convertible,
        Some("Rc") if is_shared_text("Rc") => Kind::Convertible,
        Some("Arc") if is_shared_text("Arc") => Kind::Convertible,
        _ => Kind::Plain,
    })
}

impl Prop {
    fn stored_type(&self) -> TokenStream {
        let ty = &self.ty;
        match &self.kind {
            Kind::Callback(signature) if self.is_option => {
                quote!(::core::option::Option<::ink_tui::CallbackProp<#signature>>)
            }
            Kind::Callback(signature) => quote!(::ink_tui::CallbackProp<#signature>),
            _ => quote!(#ty),
        }
    }

    /// The variable that the function's body sees.
    fn local(&self) -> TokenStream {
        let (name, ty) = (&self.name, &self.ty);
        let mutability = self.is_mutable.then(|| quote!(mut));
        let value = match &self.kind {
            Kind::Callback(_) if self.is_option => {
                quote!(::ink_tui::__private::use_optional_callback_prop(self.#name.as_ref()))
            }
            Kind::Callback(_) => quote!(::ink_tui::use_callback_prop(&self.#name)),
            _ => quote_spanned!(ty.span()=> ::core::clone::Clone::clone(&self.#name)),
        };
        quote! {
            #[allow(clippy::clone_on_copy)]
            let #mutability #name: #ty = #value;
        }
    }

    fn is_required(&self) -> bool {
        self.default.is_none()
    }

    /// The parameter type of the builder's method, and how to turn it into the stored type.
    fn setter(&self) -> (TokenStream, TokenStream) {
        let inner = &self.inner;
        let wrap = |value: TokenStream| {
            if self.is_option { quote!(::core::option::Option::Some(#value)) } else { value }
        };
        match &self.kind {
            Kind::Callback(signature) => {
                let inputs = signature.inputs.iter().map(|input| &input.ty);
                let output = &signature.output;
                (
                    quote!(impl Fn(#(#inputs),*) #output + 'static),
                    wrap(quote!(::ink_tui::CallbackProp::<#signature>::new(value))),
                )
            }
            Kind::Element => (
                quote!(impl ::ink_tui::IntoElement),
                wrap(quote!(::ink_tui::IntoElement::into_element(value))),
            ),
            Kind::Convertible => {
                (quote!(impl ::core::convert::Into<#inner>), wrap(quote!(::core::convert::Into::into(value))))
            }
            Kind::Plain => (quote!(#inner), wrap(quote!(value))),
        }
    }

    /// Like [`Prop::setter`], for values whose exact type is not known to `jsx!`. Optional props
    /// also take an `Option`.
    fn loose_setter(&self, marker: &Ident) -> Option<(TokenStream, TokenStream)> {
        let inner = &self.inner;
        let convert = |function: TokenStream| quote!(::ink_tui::__private::#function);
        Some(match (&self.kind, self.is_option) {
            (Kind::Callback(signature), false) => (
                quote!(impl ::ink_tui::__private::IntoCallbackProp<#signature, #marker>),
                convert(quote!(IntoCallbackProp::into_callback_prop(value))),
            ),
            (Kind::Callback(signature), true) => (
                quote!(impl ::ink_tui::__private::IntoOptionalCallbackProp<#signature, #marker>),
                convert(quote!(IntoOptionalCallbackProp::into_optional_callback_prop(value))),
            ),
            (Kind::Convertible, true) => (
                quote!(impl ::ink_tui::__private::IntoOptional<#inner, #marker>),
                convert(quote!(IntoOptional::into_optional(value))),
            ),
            (Kind::Plain, true) => (
                quote!(impl ::ink_tui::__private::Optional<#inner, #marker>),
                convert(quote!(Optional::optional(value))),
            ),
            (Kind::Element, true) => (
                quote!(impl ::ink_tui::IntoElement),
                quote!(::core::option::Option::Some(::ink_tui::IntoElement::into_element(value))),
            ),
            (_, false) => return None,
        })
    }
}

/// A builder that only has a `build` method once every required prop was given.
fn builder(component: &Ident, props: &[Prop], generics: &syn::Generics) -> TokenStream {
    let required: Vec<&Prop> = props.iter().filter(|prop| prop.is_required()).collect();
    let optional: Vec<&Prop> = props.iter().filter(|prop| !prop.is_required()).collect();
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let own_params: Vec<_> = generics.params.iter().collect();
    let own_arguments: Vec<TokenStream> = generics
        .params
        .iter()
        .map(|param| match param {
            syn::GenericParam::Type(param) => {
                let name = &param.ident;
                quote!(#name)
            }
            syn::GenericParam::Lifetime(param) => {
                let name = &param.lifetime;
                quote!(#name)
            }
            syn::GenericParam::Const(param) => {
                let name = &param.ident;
                quote!(#name)
            }
        })
        .collect();

    // One type parameter per required prop, which is a marker with the prop's name until it is set.
    let states: Vec<Ident> = required
        .iter()
        .map(|prop| format_ident!("__{}", prop.name.unraw(), span = prop.name.span()))
        .collect();
    let markers: Vec<Ident> = required.iter().map(|prop| prop.name.clone()).collect();
    let required_names: Vec<&Ident> = required.iter().map(|prop| &prop.name).collect();
    let required_types: Vec<TokenStream> = required.iter().map(|prop| prop.stored_type()).collect();
    let optional_names: Vec<&Ident> = optional.iter().map(|prop| &prop.name).collect();
    let optional_types: Vec<TokenStream> = optional.iter().map(|prop| prop.stored_type()).collect();
    let defaults: Vec<TokenStream> =
        optional.iter().map(|prop| prop.default.clone().unwrap_or_default()).collect();

    let setters = props.iter().map(|prop| {
        let (parameter, convert) = prop.setter();
        let marker = format_ident!("__Marker");
        let loose = prop.loose_setter(&marker);
        let (loose_parameter, loose_convert) = loose.clone().unwrap_or((parameter.clone(), convert.clone()));
        // Not every kind of prop needs to tell implementations apart.
        let loose_generics = loose_parameter.to_string().contains("__Marker").then(|| quote!(<#marker>));
        let name = &prop.name;
        let loose_name = format_ident!("__{}", name.unraw(), span = name.span());
        let docs = &prop.docs;
        match required.iter().position(|other| other.name == *name) {
            Some(position) => {
                let result: Vec<TokenStream> = states
                    .iter()
                    .enumerate()
                    .map(|(index, state)| {
                        if index == position {
                            let ty = prop.stored_type();
                            quote!(::ink_tui::__private::Provided<#ty>)
                        } else {
                            quote!(#state)
                        }
                    })
                    .collect();
                let moved: Vec<TokenStream> = required_names
                    .iter()
                    .map(|other| {
                        if *other == name { quote!(#other: ::ink_tui::__private::Provided(value)) } else { quote!(#other: self.#other) }
                    })
                    .collect();
                let set = |method: &Ident, generics: Option<&TokenStream>, parameter: &TokenStream, convert: &TokenStream| {
                    quote! {
                        #(#docs)*
                        pub fn #method #generics (self, value: #parameter) -> Builder<#(#own_arguments,)* #(#result,)*> {
                            let value = #convert;
                            Builder { #(#moved,)* #(#optional_names: self.#optional_names,)* __params: self.__params }
                        }
                    }
                };
                let strict = set(name, None, &parameter, &convert);
                let loose = set(&loose_name, loose_generics.as_ref(), &loose_parameter, &loose_convert);
                quote!(#strict #[doc(hidden)] #loose)
            }
            None => quote! {
                #(#docs)*
                pub fn #name(mut self, value: #parameter) -> Self {
                    self.#name = #convert;
                    self
                }

                #[doc(hidden)]
                pub fn #loose_name #loose_generics (mut self, value: #loose_parameter) -> Self {
                    self.#name = #loose_convert;
                    self
                }
            },
        }
    });
    let type_params = generics.type_params().map(|param| &param.ident);
    let bounds: Punctuated<TokenStream, Token![,]> = states
        .iter()
        .zip(&required_types)
        .map(|(state, ty)| quote!(#state: ::ink_tui::__private::IsProvided<#ty>))
        .collect();
    let existing_bounds = where_clause.map(|clause| {
        let predicates = &clause.predicates;
        quote!(#predicates,)
    });
    let span = Span::call_site();
    let builder_struct = quote_spanned! {span=>
        #[doc(hidden)]
        pub struct Builder<#(#own_params,)* #(#states,)*> #where_clause {
            #(#required_names: #states,)*
            #(#optional_names: #optional_types,)*
            __params: ::core::marker::PhantomData<fn() -> (#(#type_params,)*)>,
        }
    };

    quote! {
        #(
            #[doc(hidden)]
            #[allow(non_camel_case_types)]
            pub struct #markers {}
        )*

        #[allow(non_camel_case_types)]
        #builder_struct

        impl #impl_generics #component #type_generics #where_clause {
            /// Set the props one by one, then call `build`.
            pub fn builder() -> Builder<#(#own_arguments,)* #(#markers,)*> {
                Builder {
                    #(#required_names: #markers {},)*
                    #(#optional_names: #defaults,)*
                    __params: ::core::marker::PhantomData,
                }
            }
        }

        #[allow(non_camel_case_types)]
        impl<#(#own_params,)* #(#states,)*> Builder<#(#own_arguments,)* #(#states,)*> #where_clause {
            #(#setters)*

            pub fn build(self) -> #component #type_generics
            where
                #existing_bounds
                #bounds
            {
                #component {
                    #(#required_names: ::ink_tui::__private::IsProvided::take(self.#required_names),)*
                    #(#optional_names: self.#optional_names,)*
                }
            }
        }
    }
}
