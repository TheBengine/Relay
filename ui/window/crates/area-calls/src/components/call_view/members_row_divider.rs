// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/FocusMembersRowDivider.tsx

use crate::state::voice_call_layout::voice_call_layout;
use base::tr;
use css::VoiceCallView as styles;
use ui_base::focus_ring::{FocusRing, FOCUS_RING_CONTEXT};
use view::prelude::*;

const MEMBERS_ROW_HEIGHT_VAR: &str = "--voice-focus-members-row-user-height";
const MEMBERS_ROW_MIN_HEIGHT: f64 = 64.0;
const MEMBERS_ROW_MAX_FRACTION: f64 = 0.4;
const KEYBOARD_STEP: f64 = 16.0;
const KEYBOARD_STEP_LARGE: f64 = 64.0;

#[derive(Clone, Copy)]
struct Drag {
    pointer_id: i32,
    start_y: f64,
    start_height: f64,
    latest: f64,
}

type ElementBox = Ref<Option<HtmlElement>>;

fn layout_of(divider: ElementBox) -> Option<HtmlElement> {
    divider.get()?.parent_element()?.dyn_into().ok()
}
fn max_height(layout: Option<&HtmlElement>) -> f64 {
    let limit = layout.map_or(0.0, |layout| (f64::from(layout.client_height()) * MEMBERS_ROW_MAX_FRACTION).floor());
    limit.max(MEMBERS_ROW_MIN_HEIGHT)
}
fn clamp_height(height: f64, layout: Option<&HtmlElement>) -> f64 {
    height.round().min(max_height(layout)).max(MEMBERS_ROW_MIN_HEIGHT)
}

/// Between the large picture and the row of people below it.
#[component]
pub fn FocusMembersRowDivider(row: ElementBox) -> Node {
    let divider = use_ref(|| None::<HtmlElement>);
    let drag = use_ref(|| None::<Drag>);
    let ring = use_context(&FOCUS_RING_CONTEXT);
    let is_dragging = use_state(|| false);
    let aria = use_state(|| (MEMBERS_ROW_MIN_HEIGHT, MEMBERS_ROW_MIN_HEIGHT));
    let measure = move || row.get().map_or(0.0, |row| row.get_bounding_client_rect().height().round());
    let sync_aria = move || aria.set((measure(), max_height(layout_of(divider).as_ref())));
    use_layout_effect((), move || sync_aria());
    let commit = Callback::new(move |height: Option<f64>| {
        voice_call_layout().set_focus_members_row_height(height);
        let ring = ring.clone();
        view::next_frame(move || {
            sync_aria();
            ring.invalidate();
        });
    });
    let on_down = move |e: PointerEvent| {
        if !e.is_primary() || e.button() != 0 {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        let height = measure();
        drag.set(Some(Drag { pointer_id: e.pointer_id(), start_y: f64::from(e.client_y()), start_height: height, latest: height }));
        let _ = e.current_target().set_pointer_capture(e.pointer_id());
        is_dragging.set(true);
    };
    let on_move = move |e: PointerEvent| {
        let Some(mut now) = drag.get().filter(|drag| drag.pointer_id == e.pointer_id()) else { return };
        e.prevent_default();
        let layout = layout_of(divider);
        now.latest = clamp_height(now.start_height + now.start_y - f64::from(e.client_y()), layout.as_ref());
        drag.set(Some(now));
        if let Some(layout) = layout {
            let _ = layout.style().set_property(MEMBERS_ROW_HEIGHT_VAR, &format!("{}px", now.latest));
        }
    };
    let on_end = Callback::new(with!((commit) move |e: PointerEvent| {
        let Some(last) = drag.get().filter(|drag| drag.pointer_id == e.pointer_id()) else { return };
        drag.set(None);
        is_dragging.set(false);
        let target = e.current_target();
        if target.has_pointer_capture(e.pointer_id()) {
            let _ = target.release_pointer_capture(e.pointer_id());
        }
        if last.latest != last.start_height {
            commit.call(Some(last.latest));
        } else if voice_call_layout().focus_members_row_height().is_none() {
            if let Some(layout) = layout_of(divider) {
                let _ = layout.style().remove_property(MEMBERS_ROW_HEIGHT_VAR);
            }
        }
    }));
    let on_key_down = with!((commit) move |e: KeyboardEvent| {
        let layout = layout_of(divider);
        let step = if e.shift_key() { KEYBOARD_STEP_LARGE } else { KEYBOARD_STEP };
        let next = match e.key().as_str() {
            "ArrowUp" => Some(clamp_height(measure() + step, layout.as_ref())),
            "ArrowDown" => Some(clamp_height(measure() - step, layout.as_ref())),
            "Home" => Some(MEMBERS_ROW_MIN_HEIGHT),
            "End" => Some(max_height(layout.as_ref())),
            "Enter" => None,
            _ => return,
        };
        e.prevent_default();
        e.stop_propagation();
        commit.call(next);
    });
    let on_double_click = move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        commit.call(None);
    };
    let (now, max) = aria.get();
    jsx! {
        <FocusRing offset={-2} data-flx="voice.focus-members-row-divider.focus-ring">
            <div ref={divider} role="separator" tabIndex={0} aria-orientation="horizontal" aria-label={tr!("Resize members row")}
                aria-valuemin={MEMBERS_ROW_MIN_HEIGHT} aria-valuemax={max} aria-valuenow={now}
                className={styles::focusMembersRowDivider} onPointerDown={on_down} onPointerMove={on_move}
                onPointerUp={on_end.clone()} onPointerCancel={on_end.clone()} onLostPointerCapture={on_end} onKeyDown={on_key_down}
                onDoubleClick={on_double_click} data-dragging={if is_dragging.get() { "true" } else { "false" }}
                data-flx="voice.focus-members-row-divider">
                <span className={styles::focusMembersRowDividerLine} aria-hidden="true" data-flx="voice.focus-members-row-divider.line" />
            </div>
        </FocusRing>
    }
}
