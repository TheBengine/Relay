// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use ui::commands::{text_copy_commands::copy, toast_commands};
use ui::overlay::{portal_host::set_active_portal_host, PORTAL_HOST};
use ui::toast::{use_toast_anchor, ToastProps, ToastType, Toasts};
use view::prelude::*;

pub const SCENES: &[Scene] =
    &[("toasts/kinds", kinds), ("toasts/callbacks", callbacks), ("toasts/anchor", anchor), ("toasts/host", host)];

const LONG: &str = "A long sentence that has to be cut into several lines, as it says much more than what fits beside the edges of the window, and goes on a little more until the third line is reached.";

pub fn b(id: &'static str, run: impl Fn() + 'static) -> Node {
    jsx! { <button type="button" id={id} onClick={run}>{id}</button> }
}
fn show(kind: ToastType, children: impl IntoNode, ms: i32) {
    toast_commands::create_toast(ToastProps::new(kind, children).timeout(ms));
}

fn kinds() -> Node {
    jsx! { <>
        {b("success", || { toast_commands::success("Saved"); })}
        {b("error", || { toast_commands::error("Failed to save"); })}
        {b("info", || show(ToastType::Info, "For your information", 9000))}
        {b("long", || show(ToastType::Error, LONG, 9000))}
        {b("rich", || show(ToastType::Success, jsx! { <><b>"Bold"</b>" and "<i>"slanted"</i></> }, 9000))}
        {b("copy", || view::spawn(async { copy("text", false).await; }))}
        {b("copy-quietly", || view::spawn(async { copy("text", true).await; }))}
        <Toasts />
    </> }
}

fn callbacks() -> Node {
    let last = use_ref(|| Str::EMPTY);
    let told = || ToastProps::new(ToastType::Info, "Told").timeout(60000).on_close(|| log("close"));
    let show = move |props: ToastProps| last.set(toast_commands::create_toast(props));
    jsx! { <>
        {b("plain", move || show(told()))}
        {b("click", move || show(told().on_click(|| log("click"))))}
        {b("timeout", move || show(told().timeout(0).on_timeout(|| log("timeout"))))}
        {b("short", move || show(told().timeout(10)))}
        {b("default", move || show(ToastProps { timeout: None, ..told() }))}
        {b("destroy", move || toast_commands::destroy_toast(&last.get()))}
        {b("destroy-other", || toast_commands::destroy_toast("another"))}
        <Toasts />
    </> }
}

#[component]
fn Anchor(height: f64) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    use_toast_anchor(node);
    jsx! { <div ref={node} style={style! { "height" => px(height), "background" => "navy" }} /> }
}
fn anchor() -> Node {
    let heights = use_state(|| vec![50.5, 0.0]);
    jsx! { <>
        {heights.get().into_iter().enumerate().map(|(i, h)| jsx! { <Anchor key={i} height={h} /> }).collect::<Vec<_>>()}
        {b("show", || show(ToastType::Info, "Below", 60000))}
        {b("more", move || heights.set(vec![50.5, 0.0, 90.0]))}
        {b("none", move || heights.set(vec![]))}
        <Toasts />
    </> }
}

fn host() -> Node {
    let host = use_state(|| None::<HtmlElement>);
    let node = use_callback((), move |node: Option<web::Element>| host.set(node.map(JsCast::unchecked_into)));
    let shown = use_state(|| true);
    jsx! { <>
        <div id="host" ref={node} />
        {b("show", || { set_active_portal_host(None); show(ToastType::Info, "Here", 60000) })}
        {b("toggle", move || shown.toggle())}
        {host.get().filter(|_| shown.get()).map(|host| PORTAL_HOST.provide(Some(Some(host)), jsx! { <Toasts /> }))}
        {shown.get().then(|| jsx! { <Toasts ownerDocument={dom::document()} /> })}
    </> }
}
