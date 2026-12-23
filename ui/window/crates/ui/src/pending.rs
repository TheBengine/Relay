// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for parts of `ui-base` until they are there. Nothing outside `ui` uses it by name.

use view::prelude::*;

// From fluxer_app/src/features/ui/focus_ring/FocusRing.ts, without the ring itself.
#[component]
pub fn FocusRing(
    within: bool,
    #[default(true)] enabled: bool,
    focused: Option<bool>,
    #[default(0.0)] offset: f64,
    focus_target: Option<Ref<Option<HtmlElement>>>,
    ring_target: Option<Ref<Option<HtmlElement>>>,
    ring_class_name: Option<Str>,
    focus_class_name: Option<Str>,
    focus_within_class_name: Option<Str>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let _ = (within, enabled, focused, offset, focus_target, ring_target, ring_class_name, focus_class_name, focus_within_class_name);
    let child = children.only();
    let own = child.attrs();
    let mut more = rest.set("data-focus-ring-managed", "true");
    if own.get("data-flx").is_some() {
        more = more.without(&["data-flx"]);
    }
    child.with_attrs(more)
}

/// Shows its child only.
#[component]
pub fn Tooltip(text: Node, children: Node, #[rest] rest: Attrs) -> Node {
    let _ = text;
    children.only().with_attrs(rest.without(&["data-flx"]))
}
