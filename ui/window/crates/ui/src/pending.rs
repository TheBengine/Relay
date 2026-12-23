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
    // The ring's own classes would come here; without them the attribute is still there, empty.
    let class = own.text("class").unwrap_or_default();
    let mut more = rest.set("data-focus-ring-managed", "true").set("class", class);
    if own.get("data-flx").is_some() {
        more = more.without(&["data-flx"]);
    }
    child.with_attrs(more)
}

/// Shows its child only.
#[component]
pub fn Tooltip(text: Node, children: Node, #[rest] rest: Attrs) -> Node {
    let _ = (text, rest);
    children.only()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScrollAxis {
    #[default]
    Vertical,
    Horizontal,
}

// From fluxer_app/src/features/ui/components/Scroller.tsx, without its track, keys and wheel.
#[component]
pub fn Scroller(
    #[default(ScrollAxis::Vertical)] orientation: ScrollAxis,
    fade: bool,
    class_name: Option<Str>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    use css::Scroller as styles;
    let _ = fade;
    let horizontal = orientation == ScrollAxis::Horizontal;
    let (x, y) = if horizontal { ("auto", "hidden") } else { ("hidden", "auto") };
    jsx! {
        <div role="group" className={cx![styles::scrollerWrap, (horizontal, styles::horizontal)]} data-flx="ui.scroller.group">
            <div role="group" data-fluxer-scroll-container="true" className={cx![styles::scroller, class_name]}
                style={style! { "overflow-y" => y, "overflow-x" => x }} dir={horizontal.then_some("ltr")} tabIndex={-1} {..rest}>
                <div className={styles::scrollerChildren} data-flx="ui.scroller.scroller-children">{children}</div>
            </div>
        </div>
    }
}
