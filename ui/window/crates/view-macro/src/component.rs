// SPDX-License-Identifier: AGPL-3.0-or-later

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Expr, FnArg, ItemFn, Pat, PatIdent, Type};

enum Given {
    Required,
    Default(TokenStream),
}

struct Prop {
    ident: syn::Ident,
    mutable: Option<syn::token::Mut>,
    ty: Type,
    given: Given,
    docs: Vec<syn::Attribute>,
}

pub fn expand(function: ItemFn) -> syn::Result<TokenStream> {
    let ItemFn { attrs, vis, sig, block } = function;
    let name = &sig.ident;
    let mut props = Vec::new();
    let mut rest = None;
    for argument in &sig.inputs {
        let FnArg::Typed(argument) = argument else {
            return Err(syn::Error::new_spanned(argument, "a component has no self"));
        };
        let Pat::Ident(PatIdent { ident, mutability, .. }) = &*argument.pat else {
            return Err(syn::Error::new_spanned(&argument.pat, "a prop is a plain name"));
        };
        let mut given = None;
        let mut docs = Vec::new();
        let mut is_rest = false;
        for attr in &argument.attrs {
            if attr.path().is_ident("default") {
                let value: Expr = attr.parse_args()?;
                given = Some(Given::Default(quote!(::view::IntoProp::into_prop(#value))));
            } else if attr.path().is_ident("rest") {
                is_rest = true;
            } else {
                docs.push(attr.clone());
            }
        }
        if is_rest {
            rest = Some((ident.clone(), *mutability));
            continue;
        }
        let ty = (*argument.ty).clone();
        let given = given.unwrap_or_else(|| match last_name(&ty).as_deref() {
            Some("Option" | "Node" | "bool" | "Attrs") => Given::Default(quote!(::core::default::Default::default())),
            _ => Given::Required,
        });
        props.push(Prop { ident: ident.clone(), mutable: *mutability, ty, given, docs });
    }

    let builder = format_ident!("{name}Builder");
    let (idents, types): (Vec<_>, Vec<_>) = props.iter().map(|prop| (&prop.ident, &prop.ty)).unzip();
    let docs: Vec<_> = props.iter().map(|prop| &prop.docs).collect();
    let muts: Vec<_> = props.iter().map(|prop| &prop.mutable).collect();
    let required: Vec<String> = props
        .iter()
        .filter(|prop| matches!(prop.given, Given::Required))
        .map(|prop| prop.ident.to_string())
        .collect();
    let values = props.iter().map(|prop| {
        let ident = &prop.ident;
        match &prop.given {
            Given::Required => {
                let missing = format!("{name} needs `{ident}`");
                quote!(self.#ident.expect(#missing))
            }
            Given::Default(value) => quote!(match self.#ident { Some(value) => value, None => #value }),
        }
    });
    // Only a component with `#[rest]` takes attributes that are no props of its own.
    let takes = rest.is_some().then(|| quote! {
        impl ::view::TakesAttrs for #builder {
            fn attrs_mut(&mut self) -> &mut ::view::Attrs { &mut self.__attrs }
        }
    });
    let has = |name: &str, kind: &str| props.iter().any(|prop| prop.ident == name && last_name(&prop.ty).as_deref() == Some(kind));
    let children = if has("children", "Node") { quote!(props.children.clone()) } else { quote!(::view::Node::Empty) };
    let disabled = if has("disabled", "bool") { quote!(props.disabled) } else { quote!(false) };
    let takes_rest = rest.is_some();
    let bind_rest = rest.map(|(ident, mutable)| quote!(let #mutable #ident = ::core::clone::Clone::clone(rest);));
    let shown = name.to_string();
    let answer = &sig.output;
    Ok(quote! {
        #(#attrs)*
        #[derive(Clone)]
        #vis struct #name { #(#(#docs)* pub #idents: #types,)* }

        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        #vis struct #builder { __attrs: ::view::Attrs, #(#idents: ::core::option::Option<#types>,)* }
        #takes

        impl ::core::default::Default for #builder {
            fn default() -> Self { Self { __attrs: ::view::Attrs::new(), #(#idents: None,)* } }
        }

        #[allow(non_snake_case)]
        impl #builder {
            #(
                #[inline]
                pub fn #idents<M>(mut self, value: impl ::view::IntoProp<#types, M>) -> Self {
                    self.#idents = Some(::view::IntoProp::into_prop(value));
                    self
                }
            )*
            pub fn build(self) -> #name { #name { #(#idents: #values,)* } }
            pub fn more(mut self, add: impl FnOnce(::view::Attrs) -> ::view::Attrs) -> Self {
                self.__attrs = add(self.__attrs);
                self
            }
            pub fn node(mut self, key: ::core::option::Option<::view::Str>) -> ::view::Node {
                let rest = ::core::mem::take(&mut self.__attrs);
                #[allow(unused_variables)]
                static ABOUT: ::view::About = ::view::About {
                    children: |props| props.downcast_ref::<#name>().map_or(::view::Node::Empty, |props| #children),
                    disabled: |props| props.downcast_ref::<#name>().is_some_and(|props| #disabled),
                    takes_rest: #takes_rest,
                };
                let props = ::std::rc::Rc::new(self.build());
                ::view::Node::component_about(<#name as ::view::Component>::DEF, key, props, rest, &ABOUT)
            }
        }

        impl ::view::Component for #name {
            type Builder = #builder;
            const REQUIRED: &'static [&'static str] = &[#(#required),*];
            const DEF: &'static ::view::ComponentDef = {
                fn render(props: &dyn ::core::any::Any, rest: &::view::Attrs) -> ::view::Node {
                    let _ = rest;
                    let props = props.downcast_ref::<#name>().expect("props keep their type");
                    #name::render(props.clone(), rest)
                }
                #[allow(unused_variables)]
                fn same(a: &dyn ::core::any::Any, b: &dyn ::core::any::Any) -> bool {
                    #[allow(unused_imports)]
                    use ::view::same::{Known, Unknown};
                    let (Some(a), Some(b)) = (a.downcast_ref::<#name>(), b.downcast_ref::<#name>()) else { return false };
                    true #(&& (&&::view::same::Pair(&a.#idents, &b.#idents)).same())*
                }
                static DEF: ::view::ComponentDef = ::view::ComponentDef { name: #shown, render, same };
                &DEF
            };
        }

        impl #name {
            #[allow(non_snake_case, unused_variables)]
            fn render(self, rest: &::view::Attrs) #answer {
                #bind_rest
                #(let #muts #idents = self.#idents;)*
                #block
            }
        }
    })
}

fn last_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
        _ => None,
    }
}
