// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/RouterReact.tsx

use crate::pattern::Params;
use crate::route::{Match, RouteProps};
use crate::router::{NavigateOptions, Router, RouterState, Scroll, To};
use crate::utils::intercept;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Url;

#[derive(Clone)]
struct Here(Option<Rc<Router>>);
impl PartialEq for Here {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}
static ROUTER: Context<Here> = Context::new(|| Here(None));

pub fn use_router() -> Rc<Router> {
    use_context(&ROUTER).0.expect("inside a RouterProvider")
}
fn use_router_state() -> Rc<RouterState> {
    use_router().state()
}
pub fn use_location() -> Url {
    use_router_state().location.clone()
}
/// The placeholders of the page's own address: `use_params().get("channelId")`.
pub fn use_params() -> Params {
    use_router_state().params()
}

fn plain_click(e: &web_sys::MouseEvent) -> bool {
    !e.default_prevented() && e.button() == 0 && !(e.meta_key() || e.alt_key() || e.ctrl_key() || e.shift_key())
}

/// Ordinary links to our own pages do not load the page anew.
fn follow_anchor(router: &Rc<Router>, e: &web_sys::MouseEvent) {
    if !plain_click(e) {
        return;
    }
    let target = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
    let Some(anchor) = target.and_then(|t| t.closest("a[href]").ok().flatten()) else { return };
    let given = |name: &str| anchor.get_attribute(name);
    if given("download").is_some() || given("rel").as_deref() == Some("external") {
        return;
    }
    if given("target").is_some_and(|t| !t.is_empty() && t != "_self") || given("data-router-ignore").as_deref() == Some("true")
    {
        return;
    }
    let Some(href) = given("href").filter(|h| !h.is_empty() && !h.starts_with("mailto:") && !h.starts_with("tel:")) else {
        return;
    };
    let location = dom::window().location();
    let Ok(url) = location.href().and_then(|here| Url::new_with_base(&href, &here)) else { return };
    let to = To::path(url.href());
    if location.origin().ok() != Some(url.origin()) || !router.can_handle(&to, None) {
        return;
    }
    e.prevent_default();
    if !intercept(&to.to) {
        router.navigate(&to, NavigateOptions { scroll: Some(Scroll::Top), ..Default::default() });
    }
}

/// Everything inside may ask where it is. Without children it shows the page.
#[component]
pub fn RouterProvider(router: Rc<Router>, children: Node) -> Node {
    let this = Here(Some(router.clone()));
    use_effect(this.clone(), with!((router) move || {
        let click = Listener::new(&dom::body(), "click", with!((router) move |e: web_sys::MouseEvent| follow_anchor(&router, &e)));
        move || {
            drop(click);
            router.destroy();
        }
    }));
    ROUTER.provide(this, if children.is_empty() { jsx! { <Outlet /> } } else { children })
}

type Draw = Rc<dyn Fn(RouteProps, Node) -> Node>;

/// One page or layout, a component of its own.
#[component]
fn Part(props: RouteProps, draw: Draw, children: Node) -> Node {
    draw(props, children)
}

/// The page, inside the layouts on the way to it.
#[component]
pub fn Outlet() -> Node {
    let state = use_router_state();
    let mut shown = Node::default();
    for (index, Match { route, params }) in state.matches.iter().enumerate().rev() {
        let props = RouteProps { params: params.clone(), url: state.location.clone() };
        if let Some(page) = route.page.clone().filter(|_| index + 1 == state.matches.len()) {
            let draw: Draw = Rc::new(move |props, _| page(props));
            shown = jsx! { <Part key={route.id} props={props.clone()} draw={draw} /> };
        }
        if let Some(layout) = route.layout.clone() {
            shown = jsx! { <Part key={format!("{}/layout", route.id)} props={props} draw={layout}>{shown}</Part> };
        }
    }
    shown
}

/// `<Link to="/channels/@me" className=...>`. A click with a key held, or on a page that is not ours, stays the browser's.
#[component]
pub fn Link(
    to: Str,
    search: Option<Vec<(Str, Str)>>,
    hash: Option<Str>,
    state: Option<JsValue>,
    replace: bool,
    scroll: Option<Scroll>,
    #[rest] mut rest: Attrs,
    children: Node,
) -> Node {
    let router = use_router();
    let location = use_location();
    let to = To { to, search, hash };
    let href = router.resolve_to(&to, Some(&location)).map(|url| Str::from(url.href())).unwrap_or_default();
    let on_click = rest.take_handler("click");
    let click = with!((href) move |e: MouseEvent| {
        if let Some(own) = &on_click {
            own.call(e.fired());
        }
        let anchor = e.current_target();
        let elsewhere = anchor.get_attribute("target").is_some_and(|t| !t.is_empty() && t != "_self");
        if !plain_click(&e) || elsewhere || !router.can_handle(&To::path(&href), Some(&location)) {
            return;
        }
        e.prevent_default();
        if !intercept(&href) {
            router.navigate(&to, NavigateOptions { replace, state: state.clone(), scroll });
        }
    });
    jsx! {
        <a data-flx="platform.router.react.link.a.click" {..rest} href={href} onClick={click} data-router-link="true">{children}</a>
    }
}
