// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/animation/waapi

//! An animation that the browser runs by itself, off the main thread.

use super::frame::drop_later;
use std::cell::RefCell;
use view::Str;
use wasm_bindgen::prelude::*;
use web_sys::HtmlElement;

pub(crate) struct Timing {
    /// On the clock of `performance.now()`.
    pub start: f64,
    pub delay: f64,
    pub duration: f64,
    pub turns: f64,
    /// Every second turn goes back.
    pub back: bool,
}

pub(crate) struct Native {
    animation: web_sys::Animation,
    finished: RefCell<Option<Closure<dyn FnMut()>>>,
}

fn list(items: impl IntoIterator<Item = JsValue>) -> JsValue {
    items.into_iter().collect::<js_sys::Array>().into()
}

/// Every window and frame counts from when its own page came; how much later than ours that was.
fn clock_offset(element: &HtmlElement) -> f64 {
    let origin = |window: web_sys::Window| Some(window.performance()?.time_origin());
    let theirs = element.owner_document().and_then(|document| origin(document.default_view()?));
    theirs.zip(origin(view::dom::window())).map_or(0.0, |(theirs, ours)| theirs - ours)
}

impl Native {
    pub(crate) fn new(
        element: &HtmlElement,
        frames: &[(String, Vec<Str>)],
        times: Option<&[f64]>,
        eases: &[String],
        timing: Timing,
        finished: impl FnMut() + 'static,
    ) -> Option<Self> {
        let keyframes = js_sys::Object::new();
        let put = |name: &str, value: JsValue| js_sys::Reflect::set(&keyframes, &name.into(), &value).ok();
        for (name, values) in frames {
            put(name, list(values.iter().map(|value| JsValue::from_str(value))))?;
        }
        if let Some(times) = times {
            put("offset", list(times.iter().map(|time| JsValue::from_f64(*time))))?;
        }
        let options = js_sys::Object::new();
        let set = |name: &str, value: JsValue| js_sys::Reflect::set(&options, &name.into(), &value).ok();
        match eases {
            [one] => set("easing", one.into())?,
            many => put("easing", list(many.iter().map(|ease| JsValue::from_str(ease))))?,
        };
        set("duration", timing.duration.into())?;
        set("delay", timing.delay.into())?;
        set("iterations", timing.turns.into())?;
        set("direction", if timing.back { "alternate" } else { "normal" }.into())?;
        set("fill", "both".into())?;
        // Those of a frame or another window are of its own classes.
        let animate = js_sys::Reflect::get(element, &"animate".into()).ok()?.unchecked_into::<js_sys::Function>();
        let animation: web_sys::Animation = animate.call2(element, &keyframes, &options).ok()?.unchecked_into();
        animation.set_start_time(Some(timing.start - clock_offset(element)));
        let mut finished = finished;
        let finished = Closure::<dyn FnMut()>::new(move || rx::batch(&mut finished));
        animation.set_onfinish(Some(finished.as_ref().unchecked_ref()));
        Some(Self { animation, finished: RefCell::new(Some(finished)) })
    }

    pub(crate) fn cancel(self) {
        drop(self);
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        self.animation.set_onfinish(None);
        self.animation.cancel();
        // This may be happening inside its own call.
        if let Some(finished) = self.finished.borrow_mut().take() {
            drop_later(finished);
        }
    }
}
