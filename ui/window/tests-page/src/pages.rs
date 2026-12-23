// SPDX-License-Identifier: AGPL-3.0-or-later

//! A few pages with the shape of the window's own table, for the crate `router`.

use crate::log;
use router::{history, transition_to, use_params, Entered, Link, Route, Router, RouterProvider};
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::prelude::*;

thread_local! { static ROUTER: RefCell<Option<Rc<Router>>> = const { RefCell::new(None) }; }

#[component]
fn Page(name: &'static str) -> Node {
    use_effect((), move || { log(format!("+{name}")); move || log(format!("-{name}")) });
    let params = use_params();
    jsx! { <p>{name} {params.get("guild").cloned()} "/" {params.get("channel").cloned()}</p> }
}

fn table() -> Route {
    let channel = Route::new("channel").path("/channels/:guild/:channel").on_leave(|c| log(format!("left:{}", &*c.params.get("channel").unwrap().clone())));
    Route::new("root").path("/").children([
        Route::new("none").path("/__none").page(|_| jsx! { <Page name="none" /> }),
        Route::new("home").path("/home").on_enter(|_| Entered::redirect("/channels/@me")),
        Route::new("app").on_enter(|_| { log("guard"); Entered::Stay }).layout(|_, page| jsx! { <main id="app">{page}</main> }).children([
            Route::new("me").path("/channels/@me").page(|_| jsx! { <Page name="me" /> }),
            Route::new("guild").path("/channels/:guild")
                .layout(|_, page| jsx! { <><Page name="guild" />{page}</> })
                .children([channel.page(|_| jsx! { <Page name="channel" /> })]),
            Route::new("closed").path("/closed").on_enter(|_| Entered::NotFound),
        ]),
    ])
}

#[component]
pub fn Pages() -> Node {
    let router = use_memo((), || {
        transition_to("/home");
        let router = Router::new(table(), "none");
        ROUTER.with(|kept| *kept.borrow_mut() = Some(router.clone()));
        Shared(router)
    });
    jsx! {
        <RouterProvider router={router.0}>
            <router::Outlet />
            <a id="plain" href="/channels/7/8">"plain"</a>
            <Link id="link" to="/channels/7/9" className="own">"link"</Link>
            <a id="out" href="/elsewhere/1/2/3">"out"</a>
        </RouterProvider>
    }
}
#[derive(Clone)]
struct Shared(Rc<Router>);

#[wasm_bindgen]
pub fn go_to(path: &str) { transition_to(path) }
#[wasm_bindgen]
pub fn go_back() { history().back() }
