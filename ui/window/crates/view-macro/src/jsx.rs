// SPDX-License-Identifier: AGPL-3.0-or-later

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned, ToTokens};
use rstml::node::{Node, NodeAttribute, NodeBlock, NodeElement, NodeName};
use rstml::{Infallible, Parser, ParserConfig};
use syn::spanned::Spanned;
use syn::{Block, Expr, ExprRange, Stmt};

pub fn expand(input: TokenStream) -> TokenStream {
    let config = ParserConfig::new().recover_block(false);
    let (nodes, errors) = Parser::new(config).parse_recoverable(input).split_vec();
    let mut problems: Vec<TokenStream> = errors.into_iter().map(|error| error.emit_as_expr_tokens()).collect();
    let mut nodes: Vec<TokenStream> = nodes.iter().filter_map(|n| node(n, &mut problems)).collect();
    let shown = match nodes.len() {
        0 => quote!(::view::Node::Empty),
        1 => nodes.remove(0),
        _ => quote!(::view::Node::fragment(::std::vec![#(#nodes),*])),
    };
    quote!({ #[allow(unused_braces)] { #(#problems;)* #shown } })
}

fn problem(problems: &mut Vec<TokenStream>, span: Span, text: &str) {
    problems.push(syn::Error::new(span, text).into_compile_error());
}

fn node(node: &Node, problems: &mut Vec<TokenStream>) -> Option<TokenStream> {
    match node {
        Node::Element(element) => Some(any_element(element, problems)),
        Node::Fragment(fragment) => {
            let children = children(&fragment.children, problems);
            Some(quote!(::view::Node::fragment(::std::vec![#(#children),*])))
        }
        Node::Text(text) => {
            let value = &text.value;
            Some(quote!(::view::IntoNode::into_node(#value)))
        }
        Node::Block(NodeBlock::ValidBlock(block)) if block.stmts.is_empty() => None,
        Node::Block(NodeBlock::ValidBlock(block)) => {
            let value = value_of(block);
            Some(quote_spanned!(block.span()=> ::view::IntoNode::into_node(#value)))
        }
        Node::Comment(_) => None,
        Node::RawText(text) => {
            problem(problems, text.span(), "text stands in quotes: \"text\"");
            None
        }
        other => {
            problem(problems, other.span(), "this has no meaning here");
            None
        }
    }
}

/// `{x}` is `x`, not a block with `x` in it, so that types can be worked out through it.
fn value_of(block: &Block) -> TokenStream {
    match block.stmts.as_slice() {
        [Stmt::Expr(expr, None)] => expr.to_token_stream(),
        _ => block.to_token_stream(),
    }
}

fn children(nodes: &[Node], problems: &mut Vec<TokenStream>) -> Vec<TokenStream> {
    nodes.iter().filter_map(|child| node(child, problems)).collect()
}

fn any_element(element: &NodeElement<Infallible>, problems: &mut Vec<TokenStream>) -> TokenStream {
    let name = element.name();
    let text = name.to_string().replace(' ', "");
    let is_component = text.rsplit("::").next().and_then(|last| last.chars().next()).is_some_and(char::is_uppercase);
    if is_component {
        component(element, name, problems)
    } else {
        plain_element(element, &text, problems)
    }
}

enum Given {
    /// `name={value}`, or `name` alone for true.
    Named(String, Span, TokenStream),
    /// `{..attrs}`
    Spread(TokenStream),
}

fn attributes(element: &NodeElement<Infallible>, problems: &mut Vec<TokenStream>) -> Vec<Given> {
    let mut given = Vec::new();
    for attribute in element.attributes() {
        match attribute {
            NodeAttribute::Attribute(attribute) => {
                let name = attribute.key.to_string().replace(' ', "");
                let value = match attribute.value() {
                    None => quote!(true),
                    Some(Expr::Block(block)) if block.label.is_none() && block.attrs.is_empty() => value_of(&block.block),
                    Some(value) => value.to_token_stream(),
                };
                given.push(Given::Named(name, attribute.key.span(), value));
            }
            NodeAttribute::Block(NodeBlock::ValidBlock(block)) => match block.stmts.as_slice() {
                [Stmt::Expr(Expr::Range(ExprRange { start: None, end: Some(spread), .. }), None)] => {
                    given.push(Given::Spread(spread.to_token_stream()));
                }
                _ => problem(problems, block.span(), "only {..attrs} can stand here"),
            },
            other => problem(problems, other.span(), "not understood"),
        }
    }
    given
}

fn key_of(given: &mut Vec<Given>) -> TokenStream {
    let place = given.iter().position(|given| matches!(given, Given::Named(name, ..) if name == "key"));
    match place.map(|place| given.remove(place)) {
        Some(Given::Named(_, span, value)) => {
            quote_spanned!(span=> ::core::option::Option::Some(::view::Str::from((#value).to_string())))
        }
        _ => quote!(::core::option::Option::None),
    }
}

/// `.set(...)`, `.on(...)` or `.refer(...)` for one attribute of an element.
fn attribute(given: Given) -> TokenStream {
    let (name, span, value) = match given {
        Given::Spread(value) => return quote!(.merge(::core::convert::Into::<::view::Attrs>::into(#value))),
        Given::Named(name, span, value) => (name, span, value),
    };
    if name == "ref" {
        return quote_spanned!(span=> .refer(#value));
    }
    if name == "dangerouslySetInnerHTML" {
        return quote_spanned!(span=> .put("innerHTML", ::view::Attr::Html(::view::Str::from(#value))));
    }
    if let Some(event) = name.strip_prefix("on").filter(|event| event.starts_with(char::is_uppercase)) {
        let mut event = event.to_lowercase();
        let capture = event.ends_with("capture") && !event.contains("pointercapture");
        if capture {
            event.truncate(event.len() - "capture".len());
        }
        let event = match event.as_str() {
            "focus" => "focusin",
            "blur" => "focusout",
            "doubleclick" => "dblclick",
            other => other,
        };
        return if capture {
            quote_spanned!(span=> .on_capture(#event, #value))
        } else {
            quote_spanned!(span=> .on(#event, #value))
        };
    }
    let name = html_name(&name);
    quote_spanned!(span=> .set(#name, #value))
}

/// React's names for attributes, as the browser spells them.
fn html_name(name: &str) -> String {
    match name {
        "className" => "class".into(),
        "htmlFor" => "for".into(),
        "defaultValue" => "default_value".into(),
        "defaultChecked" => "default_checked".into(),
        "acceptCharset" => "accept-charset".into(),
        "httpEquiv" => "http-equiv".into(),
        // SVG keeps these as they are.
        "viewBox" | "preserveAspectRatio" | "gradientUnits" | "gradientTransform" | "patternUnits"
        | "patternContentUnits" | "patternTransform" | "maskUnits" | "maskContentUnits" | "clipPathUnits"
        | "filterUnits" | "primitiveUnits" | "stdDeviation" | "baseFrequency" | "numOctaves" | "stitchTiles"
        | "pathLength" | "textLength" | "lengthAdjust" | "startOffset" | "refX" | "refY" | "markerWidth"
        | "markerHeight" | "markerUnits" | "spreadMethod" | "attributeName" | "repeatCount" | "keyTimes"
        | "keySplines" | "calcMode" | "tableValues" | "edgeMode" | "kernelMatrix" | "surfaceScale"
        | "xChannelSelector" | "yChannelSelector" | "zoomAndPan" => name.into(),
        _ if name.contains('-') || !name.contains(char::is_uppercase) => name.into(),
        _ if is_dashed_svg(name) => {
            let mut dashed = String::new();
            for letter in name.chars() {
                if letter.is_uppercase() {
                    dashed.push('-');
                }
                dashed.extend(letter.to_lowercase());
            }
            dashed
        }
        _ => name.to_lowercase(),
    }
}

fn is_dashed_svg(name: &str) -> bool {
    ["stroke", "fill", "clip", "stop", "font", "text", "color", "flood", "lighting", "marker", "dominant",
        "alignment", "baseline", "paint", "shape", "vector", "letter", "word", "image", "pointer", "writing"]
        .iter()
        .any(|start| name.strip_prefix(start).is_some_and(|rest| rest.starts_with(char::is_uppercase)))
        && !matches!(name, "colorScheme")
}

fn plain_element(element: &NodeElement<Infallible>, tag: &str, problems: &mut Vec<TokenStream>) -> TokenStream {
    let mut given = attributes(element, problems);
    let key = key_of(&mut given);
    let attributes = given.into_iter().map(attribute);
    let children = children(&element.children, problems);
    // The tag as a path would make editors look for a function; as text it is just a name.
    quote! {
        ::view::Node::element(#tag, #key, ::view::Attrs::new()#(#attributes)*, ::std::vec![#(#children),*])
    }
}

fn component(element: &NodeElement<Infallible>, name: &NodeName, problems: &mut Vec<TokenStream>) -> TokenStream {
    let mut given = attributes(element, problems);
    let key = key_of(&mut given);
    let mut names = Vec::new();
    let mut setters = Vec::new();
    for given in given {
        match given {
            Given::Named(name, span, value) if name != "ref" && !name.contains('-') => {
                let name = snake(&name);
                let ident = syn::parse_str::<syn::Ident>(&name)
                    .map(|_| format_ident!("{name}", span = span))
                    .unwrap_or_else(|_| format_ident!("r#{name}", span = span));
                names.push(name);
                setters.push(quote_spanned!(span=> .#ident(#value)));
            }
            // In its place among the others: what stands later wins.
            other => {
                let more = attribute(other);
                setters.push(quote!(.more(|__given| __given #more)));
            }
        }
    }
    let inside: Vec<&Node> = element
        .children
        .iter()
        .filter(|child| !matches!(child, Node::Comment(_)))
        .filter(|child| !matches!(child, Node::Block(NodeBlock::ValidBlock(block)) if block.stmts.is_empty()))
        .collect();
    match inside.as_slice() {
        [] => {}
        // As it is, so that a component can take a function (or anything) as its child.
        [Node::Block(NodeBlock::ValidBlock(block))] => {
            let value = value_of(&block);
            names.push("children".into());
            setters.push(quote_spanned!(block.span()=> .children(#value)));
        }
        _ => {
            let children = children(&element.children, problems);
            let children = match children.as_slice() {
                [one] => one.clone(),
                _ => quote!(::view::Node::fragment(::std::vec![#(#children),*])),
            };
            names.push("children".into());
            setters.push(quote!(.children(#children)));
        }
    }
    let span = name.span();
    let missing = quote_spanned! {span=>
        const _: () = assert!(
            ::view::has_all(<#name as ::view::Component>::REQUIRED, &[#(#names),*]),
            "a required prop is missing; see REQUIRED of this component",
        );
    };
    quote! {{
        #missing
        #[allow(unused_imports)]
        use ::view::TakesAttrs as _;
        <<#name as ::view::Component>::Builder as ::core::default::Default>::default()
            #(#setters)*
            .node(#key)
    }}
}

/// `isOwner` and `is_owner` name the same prop.
fn snake(name: &str) -> String {
    let mut snake = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.extend(letter.to_lowercase());
    }
    snake
}
