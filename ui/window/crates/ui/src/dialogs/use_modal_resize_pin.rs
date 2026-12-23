// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/useModalResizePin.ts

//! While the user pulls at the edge of the window, a dialog stays where it is and glides to the middle after that.

use view::prelude::*;
use view::web::{CssStyleDeclaration, Element, TransitionEvent};

const SETTLE_DURATION_MS: u32 = 200;
const SETTLE_EASING: &str = "cubic-bezier(0.2, 0, 0, 1)";
const SETTLE_EPSILON_PX: f64 = 0.5;

fn write(css: &CssStyleDeclaration, values: &[(&str, &str)]) {
    for (name, value) in values {
        let _ = css.set_property(name, value);
    }
}
const STILL: [(&str, &str); 2] = [("transition", ""), ("transform", "")];
const UNPINNED: [(&str, &str); 3] = [("position", ""), ("left", ""), ("top", "")];

pub(super) fn use_modal_resize_pin(node: Ref<Option<Element>>, is_resizing: bool, prefers_reduced_motion: bool) {
    let is_pinned = use_ref(|| false);
    use_layout_effect((is_resizing, prefers_reduced_motion), move || {
        let node = node.get()?;
        let css = node.unchecked_ref::<HtmlElement>().style();
        if is_resizing {
            let rect = node.get_bounding_client_rect();
            is_pinned.set(true);
            write(&css, &STILL);
            let clamp = |at: f64, size: f64| format!("clamp(0px, {at}px, max(0px, 100% - {size}px))");
            let (left, top) = (clamp(rect.left(), rect.width()), clamp(rect.top(), rect.height()));
            write(&css, &[("position", "absolute"), ("left", &left), ("top", &top)]);
            return None;
        }
        if !is_pinned.replace(false) {
            return None;
        }
        let first = node.get_bounding_client_rect();
        write(&css, &UNPINNED);
        let last = node.get_bounding_client_rect();
        let (x, y) = (first.left() - last.left(), first.top() - last.top());
        if prefers_reduced_motion || (x.abs() < SETTLE_EPSILON_PX && y.abs() < SETTLE_EPSILON_PX) {
            write(&css, &STILL);
            return None;
        }
        write(&css, &[("transition", "none"), ("transform", &format!("translate({x}px, {y}px)"))]);
        let glides = css.clone();
        let settle = Frame::next(move |_| {
            let transition = format!("transform {SETTLE_DURATION_MS}ms {SETTLE_EASING}");
            write(&glides, &[("transition", &transition), ("transform", "translate(0px, 0px)")]);
        });
        let clear = Listener::new(&node, "transitionend", move |event: TransitionEvent| {
            if event.property_name() == "transform" {
                write(&css, &STILL);
            }
        });
        Some((settle, clear))
    });
    use_effect((), move || {
        move || {
            if let Some(node) = node.get() {
                let css = node.unchecked_ref::<HtmlElement>().style();
                write(&css, &UNPINNED);
                write(&css, &STILL);
            }
        }
    });
}
