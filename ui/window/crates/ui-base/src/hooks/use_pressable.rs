// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/usePressable.ts

use super::swipe_velocity::{calculate_swipe_velocity, now, push_velocity_sample, VelocitySample, SWIPE_VELOCITY_THRESHOLD};
use view::prelude::*;

const PRESS_MOVEMENT_THRESHOLD: f64 = 10.0;

thread_local! {
    static IS_TOUCH_DEVICE: bool = dom::window()
        .match_media("(hover: none) and (pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());
}

/// The device has no mouse. Asked once, when the window opens.
pub fn is_touch_device() -> bool {
    IS_TOUCH_DEVICE.with(|is| *is)
}

/// Pressed looks for a finger; a mouse never presses.
/// `let press = use_pressable(disabled); <button className={cx![(press.is_pressed, ..)]} {..press.pressable_props}>`
pub struct Pressable {
    pub is_pressed: bool,
    pub pressable_props: Attrs,
}

#[derive(Clone, Copy)]
struct Press {
    pressed: State<bool>,
    start: Ref<Option<(f64, f64)>>,
    pointer: Ref<Option<i32>>,
    highlight: Ref<Option<Timer>>,
    samples: Ref<Vec<VelocitySample>>,
    intent: Ref<bool>,
}

impl Press {
    fn clear(self) {
        self.highlight.set(None);
        self.pressed.set(false);
        self.start.set(None);
        self.pointer.set(None);
        self.samples.set(Vec::new());
        self.intent.set(false);
    }

    fn down(self, e: &PointerEvent) {
        if e.pointer_type() != "touch" {
            return;
        }
        let (x, y) = (dom::client_x(e), dom::client_y(e));
        self.pointer.set(Some(e.pointer_id()));
        self.start.set(Some((x, y)));
        self.samples.set(vec![VelocitySample { x, y, timestamp: now() }]);
        self.intent.set(true);
        self.highlight.set(Some(Timer::after(0, move || {
            if self.intent.get() {
                self.pressed.set(true);
            }
        })));
    }

    fn moved(self, e: &PointerEvent) {
        let Some((start_x, start_y)) = self.start.get().filter(|_| self.pointer.get() == Some(e.pointer_id())) else {
            return;
        };
        let (x, y) = (dom::client_x(e), dom::client_y(e));
        self.samples.update(|samples| push_velocity_sample(samples, x, y));
        let far = (x - start_x).abs() > PRESS_MOVEMENT_THRESHOLD || (y - start_y).abs() > PRESS_MOVEMENT_THRESHOLD;
        if far || self.samples.with(|samples| calculate_swipe_velocity(samples, now())) > SWIPE_VELOCITY_THRESHOLD {
            self.clear();
        }
    }

    fn ended(self, e: &PointerEvent) {
        if self.pointer.get() == Some(e.pointer_id()) {
            self.clear();
        }
    }
}

pub fn use_pressable(disabled: bool) -> Pressable {
    let press = Press {
        pressed: use_state(|| false),
        start: use_ref(|| None),
        pointer: use_ref(|| None),
        highlight: use_ref(|| None),
        samples: use_ref(Vec::new),
        intent: use_ref(|| false),
    };
    use_effect((), move || {
        is_touch_device().then(|| {
            let how = Listen { capture: true, passive: Some(true), once: false };
            let listener = Listener::with(&dom::window(), "scroll", how, move |_: web::Event| {
                if press.intent.get() {
                    press.clear();
                }
            });
            move || {
                drop(listener);
                press.highlight.set(None);
            }
        })
    });
    let mut pressable_props = Attrs::new();
    if is_touch_device() {
        pressable_props = pressable_props
            .on("pointerdown", move |e: PointerEvent| {
                if !disabled {
                    press.down(&e);
                }
            })
            .on("pointermove", move |e: PointerEvent| press.moved(&e))
            .on("pointerup", move |e: PointerEvent| press.ended(&e))
            .on("pointercancel", move |e: PointerEvent| press.ended(&e))
            .on("pointerleave", move |e: PointerEvent| press.ended(&e));
    }
    Pressable { is_pressed: press.pressed.get(), pressable_props }
}
