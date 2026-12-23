// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TypingUsers.tsx

//! The small avatars before the names of those who write glide in and out.

use css::TypingUsers as styles;
use view::js_sys::{Array, Object, Promise, Reflect};
use view::prelude::*;
use view::web::{Animation, DomRect, Element};

const TYPING_AVATAR_GLIDE_MS: f64 = 150.0;

#[derive(Clone, Debug, PartialEq)]
pub struct AvatarSlotLayout {
    pub width: f64,
    pub visible_count: usize,
    pub shows_overflow: bool,
}
impl AvatarSlotLayout {
    pub fn is_filled_differently(&self, other: &Self) -> bool {
        self.visible_count != other.visible_count || self.shows_overflow != other.shows_overflow
    }
}

/// How the avatars looked before, to let those leave that are gone.
pub struct AvatarSlotSnapshot {
    pub layout: AvatarSlotLayout,
    clone: Element,
}

fn object(entries: &[(&str, JsValue)]) -> Object {
    let object = Object::new();
    for (name, value) in entries {
        let _ = Reflect::set(&object, &(*name).into(), value);
    }
    object
}

fn keyframe(opacity: f64, x: f64, scale: f64) -> Object {
    object(&[("opacity", opacity.into()), ("transform", format!("translateX({x}px) scale({scale})").into())])
}

fn timing(extra: Option<(&str, &str)>) -> Object {
    let timing = object(&[("duration", TYPING_AVATAR_GLIDE_MS.into()), ("easing", "ease-out".into())]);
    if let Some((name, value)) = extra {
        let _ = Reflect::set(&timing, &name.into(), &value.into());
    }
    timing
}

fn animate(element: &Element, keyframes: &[Object], timing: &Object) -> Option<Animation> {
    let run: view::js_sys::Function = Reflect::get(element, &"animate".into()).ok()?.dyn_into().ok()?;
    run.call2(element, &keyframes.iter().collect::<Array>(), timing).ok()?.dyn_into().ok()
}

/// From the side at which a line begins.
fn get_logical_lead(element: &Element, slot: &DomRect, direction: f64) -> f64 {
    let rect = element.get_bounding_client_rect();
    if direction > 0.0 { rect.left() - slot.left() } else { slot.right() - rect.right() }
}

struct SlotParts {
    avatars: Vec<Element>,
    overflow: Option<Element>,
}
fn get_avatar_slot_parts(slot: &Element) -> SlotParts {
    let children = |of: &Element| {
        let all = of.children();
        (0..all.length()).filter_map(move |at| all.item(at)).collect::<Vec<_>>()
    };
    let is_overflow = |element: &Element| element.class_list().contains(styles::avatarOverflow);
    let own = children(slot);
    let overflow = own.iter().find(|child| is_overflow(child)).cloned();
    let stack = own.first().filter(|first| !is_overflow(first));
    SlotParts { avatars: stack.map(children).unwrap_or_default(), overflow }
}

fn leaving_in(slot: &Element) -> Vec<Element> {
    let all = slot.get_elements_by_class_name(styles::avatarSlotLeaving);
    (0..all.length()).filter_map(|at| all.item(at)).collect()
}

pub fn snapshot_avatar_slot(slot: &HtmlElement, layout: AvatarSlotLayout) -> Option<AvatarSlotSnapshot> {
    let clone: Element = slot.clone_node_with_deep(true).ok()?.dyn_into().ok()?;
    leaving_in(&clone).iter().for_each(Element::remove);
    Some(AvatarSlotSnapshot { layout, clone })
}

fn hide(element: &Element) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property("visibility", "hidden");
    }
}

pub fn animate_avatar_slot_change(slot: &HtmlElement, text: &HtmlElement, previous: AvatarSlotSnapshot, next: &AvatarSlotLayout) {
    let style = view::dom::window().get_computed_style(text).ok().flatten();
    let is_rtl = style.and_then(|style| style.get_property_value("direction").ok()).is_some_and(|direction| direction == "rtl");
    let direction = if is_rtl { -1.0 } else { 1.0 };
    let before = previous.layout;
    let offset = (before.width - next.width) * direction;
    if offset != 0.0 {
        let step = |x: f64| object(&[("transform", format!("translateX({x}px)").into())]);
        animate(text, &[step(offset), step(0.0)], &timing(Some(("composite", "add"))));
    }
    let slot_rect = slot.get_bounding_client_rect();
    let growth = (next.width - before.width).max(0.0);
    let shrink = (before.width - next.width).max(0.0);
    let current = get_avatar_slot_parts(slot);
    let new_overflow = current.overflow.filter(|_| next.shows_overflow && !before.shows_overflow);
    let entering = current.avatars.into_iter().take(next.visible_count).skip(before.visible_count).chain(new_overflow);
    for item in entering {
        let start = -growth.min(get_logical_lead(&item, &slot_rect, direction)) * direction;
        let waiting = keyframe(0.0, start * 0.8, 0.8);
        let _ = Reflect::set(&waiting, &"offset".into(), &0.2.into());
        animate(&item, &[keyframe(0.0, start, 0.8), waiting, keyframe(1.0, 0.0, 1.0)], &timing(None));
    }
    let leaving = previous.clone;
    let parts = get_avatar_slot_parts(&leaving);
    let mut leaving_items = Vec::new();
    for (index, avatar) in parts.avatars.into_iter().enumerate() {
        if index < next.visible_count { hide(&avatar) } else { leaving_items.push(avatar) }
    }
    if let Some(overflow) = parts.overflow {
        if next.shows_overflow { hide(&overflow) } else { leaving_items.push(overflow) }
    }
    if leaving_items.is_empty() {
        return;
    }
    let _ = leaving.class_list().add_1(styles::avatarSlotLeaving);
    for (name, value) in [("aria-hidden", "true"), ("inert", ""), ("data-flx", "channel.typing-users.avatar-slot-leaving")] {
        let _ = leaving.set_attribute(name, value);
    }
    let _ = slot.append_child(&leaving);
    let finished = leaving_items.iter().filter_map(|item| {
        let end = -shrink.min(get_logical_lead(item, &slot_rect, direction)) * direction;
        let leave = animate(item, &[keyframe(1.0, 0.0, 1.0), keyframe(0.0, end, 0.8)], &timing(Some(("fill", "forwards"))))?;
        leave.finished().ok()
    });
    let finished = Promise::all_settled(&finished.collect::<Array>());
    view::spawn(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(finished).await;
        leaving.remove();
    });
}
