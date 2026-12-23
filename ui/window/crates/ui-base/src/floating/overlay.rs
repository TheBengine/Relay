// SPDX-License-Identifier: AGPL-3.0-or-later
// After FloatingOverlay of @floating-ui/react

use std::cell::Cell;
use view::prelude::*;
use view::Attr;

thread_local! {
    static LOCKS: Cell<u32> = const { Cell::new(0) };
    static PADDING: Cell<&'static str> = const { Cell::new("padding-right") };
}
const SCROLLBAR: &str = "--floating-ui-scrollbar-width";

fn lock_scroll() {
    let (Some(root), css) = (dom::document().document_element(), dom::body().style()) else { return };
    let left = crate::utils::js::round(root.get_bounding_client_rect().left()) + f64::from(root.scroll_left());
    PADDING.set(if left != 0.0 { "padding-left" } else { "padding-right" });
    let width = dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0);
    let scrollbar = width - f64::from(root.client_width());
    let _ = css.set_property("overflow", "hidden");
    let _ = css.set_property(SCROLLBAR, &px(scrollbar));
    if scrollbar != 0.0 {
        let _ = css.set_property(PADDING.get(), &px(scrollbar));
    }
}
fn unlock_scroll() {
    let css = dom::body().style();
    for name in ["overflow", PADDING.get(), SCROLLBAR] {
        let _ = css.remove_property(name);
    }
}

/// Covers the page behind something; with `lock_scroll` the page does not scroll meanwhile.
#[component]
pub fn FloatingOverlay(lock_scroll: bool, children: Node, #[rest] rest: Attrs) -> Node {
    use_layout_effect(lock_scroll, move || {
        lock_scroll.then(|| {
            LOCKS.set(LOCKS.get() + 1);
            if LOCKS.get() == 1 {
                self::lock_scroll();
            }
            || {
                LOCKS.set(LOCKS.get().saturating_sub(1));
                if LOCKS.get() == 0 {
                    unlock_scroll();
                }
            }
        })
    });
    let style = style! {
        "position" => "fixed", "overflow" => "auto", "top" => px(0), "right" => px(0), "bottom" => px(0), "left" => px(0),
    };
    let style = match rest.get("style") {
        Some(Attr::Style(own)) => style.merge(own.clone()),
        _ => style,
    };
    jsx!(<div {..rest} style={style}>{children}</div>)
}
