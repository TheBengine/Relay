// SPDX-License-Identifier: AGPL-3.0-or-later

//! `jsx!` and `#[component]`; see `docs/PORTING.md` for how they are used.

mod component;
mod jsx;

use proc_macro::TokenStream;

/// HTML in Rust, written as in TSX.
#[proc_macro]
pub fn jsx(input: TokenStream) -> TokenStream {
    jsx::expand(input.into()).into()
}

/// Turns `fn Name(prop: Type, ...) -> Node` into a component for `jsx!`.
#[proc_macro_attribute]
pub fn component(_: TokenStream, input: TokenStream) -> TokenStream {
    let function = syn::parse_macro_input!(input as syn::ItemFn);
    component::expand(function).unwrap_or_else(syn::Error::into_compile_error).into()
}
