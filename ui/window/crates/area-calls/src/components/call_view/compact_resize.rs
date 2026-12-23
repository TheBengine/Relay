// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/compact_voice_call_view/useCompactVoiceCallResize.ts

use super::compact_metrics::{max_height_in_layout, max_height_in_window, MESSAGES_SLIVER};
use crate::state::compact_voice_call_height::{compact_voice_call_height, COMPACT_VOICE_CALL_HEIGHT_MIN};
use base::tr;
use css::{CompactVoiceCallView as styles, VoiceCallView as call_styles};
use std::cell::RefCell;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::utils::app_zoom::app_zoom_viewport_size;
use view::prelude::*;

const DRAG_THRESHOLD_SQUARED: f64 = 9.0;
const HEIGHT_STEP: f64 = 16.0;
const CHANNEL_GRID_SELECTOR: &str = r#"[data-flx="channel.channel-view.channel-view-scaffold.channel-grid"]"#;
const CHAT_AREA_SLOT_SELECTOR: &str = r#"[data-flx="channel.channel-view.channel-view-scaffold.chat-area-slot"]"#;
const COMPOSER_SELECTOR: &str = r#"[data-flx="channel.channel-chat-layout.textarea-area"]"#;
const TYPING_AREA_SELECTOR: &str = r#"[data-flx="channel.channel-chat-layout.typing-area"]"#;

#[derive(Clone, Copy)]
struct Drag {
    pointer_id: i32,
    start_y: f64,
    start_height: f64,
    is_dragging: bool,
    last_height: Option<f64>,
}

#[derive(Clone, PartialEq)]
pub struct CompactResize {
    /// `None` where the height is not the user's choice.
    pub height: Option<f64>,
    pub max_height: f64,
    pub is_resizing: bool,
    pub on_pointer_down: Callback<PointerEvent>,
    pub on_key_down: Callback<KeyboardEvent>,
}

type ElementBox = Ref<Option<HtmlElement>>;

fn find(grid: &web::Element, selector: &str) -> Option<web::Element> {
    grid.query_selector(selector).ok().flatten()
}
fn grid_around(container: ElementBox) -> Option<web::Element> {
    container.get()?.closest(CHANNEL_GRID_SELECTOR).ok().flatten()
}
fn fallback_max_height() -> f64 {
    max_height_in_window(app_zoom_viewport_size(&dom::document()).1)
}

/// As high as leaves room for the composer and a sliver of the messages.
fn measure_max_height(container: ElementBox) -> f64 {
    let measured = || {
        let grid = grid_around(container)?;
        let chat = find(&grid, CHAT_AREA_SLOT_SELECTOR)?.get_bounding_client_rect();
        let composer = find(&grid, COMPOSER_SELECTOR)?.get_bounding_client_rect();
        let typing = find(&grid, TYPING_AREA_SELECTOR).map_or(0.0, |typing| typing.get_bounding_client_rect().height());
        let span = chat.bottom() - container.get()?.get_bounding_client_rect().top();
        (span > 0.0).then(|| max_height_in_layout(span, composer.height() + typing + MESSAGES_SLIVER))
    };
    measured().unwrap_or_else(fallback_max_height)
}

pub fn use_compact_resize(container: ElementBox, height_key: &Str, is_resizable: bool) -> CompactResize {
    let height_key = height_key.clone();
    let max_height = use_state(fallback_max_height);
    let stored = |key: &Str| rx::untracked(|| compact_voice_call_height().get_starting_height(key)).unwrap_or(COMPACT_VOICE_CALL_HEIGHT_MIN);
    let clamp = move |height: f64| height.round().min(max_height.get()).max(COMPACT_VOICE_CALL_HEIGHT_MIN);
    let height = use_state(|| is_resizable.then(|| clamp(stored(&height_key))));
    let is_resizing = use_state(|| false);
    let drag = use_ref(|| None::<Drag>);
    let listeners = use_ref(Vec::<Listener>::new);
    let pending = use_ref(|| None::<(f64, Frame)>);

    use_effect(is_resizable, move || {
        if !is_resizable {
            return None;
        }
        let frame = Rc::new(RefCell::new(None::<Frame>));
        let schedule = Rc::new(with!((frame) move || {
            frame.replace(Some(Frame::next(move |_| {
                max_height.set(measure_max_height(container));
            })));
        }));
        schedule();
        let resized = Listener::new(&dom::window(), "resize", with!((schedule) move |_: web::Event| schedule()));
        let below: Vec<web::Element> = grid_around(container)
            .map(|grid| [COMPOSER_SELECTOR, TYPING_AREA_SELECTOR].iter().filter_map(|selector| find(&grid, selector)).collect())
            .unwrap_or_default();
        let watch = ResizeWatch::new(&below.iter().collect::<Vec<_>>(), move |_| schedule());
        Some(move || drop((resized, watch, frame)))
    });
    let limit = max_height.get();
    use_layout_effect((height_key.clone(), is_resizable, limit), with!((height_key) move || {
        if is_resizable {
            height.set(Some(clamp(stored(&height_key))));
        }
    }));
    let resizing = is_resizing.get();
    use_effect(resizing, move || {
        if !resizing {
            return None;
        }
        let style = dom::body().style();
        let before = ["cursor", "user-select"].map(|name| (name, style.get_property_value(name).unwrap_or_default()));
        let _ = style.set_property("cursor", "ns-resize");
        let _ = style.set_property("user-select", "none");
        Some(move || {
            for (name, value) in &before {
                let _ = style.set_property(name, value);
            }
        })
    });
    use_effect((), move || move || {
        listeners.set(Vec::new());
        pending.set(None);
    });

    let persist = Callback::new(with!((height_key) move |next: f64| {
        height.set(Some(compact_voice_call_height().set_height_for_key(&height_key, clamp(next))));
    }));
    let flush = move |y: f64| {
        let Some(mut now) = drag.get() else { return };
        let delta = y - now.start_y;
        if !now.is_dragging {
            if delta * delta <= DRAG_THRESHOLD_SQUARED {
                return;
            }
            now.is_dragging = true;
            is_resizing.set(true);
        }
        let next = clamp(now.start_height + delta);
        now.last_height = Some(next);
        drag.set(Some(now));
        height.set(Some(next));
    };
    let on_move = move |e: web::PointerEvent| {
        if drag.get().is_none_or(|drag| drag.pointer_id != e.pointer_id()) {
            return;
        }
        e.prevent_default();
        let y = f64::from(e.client_y());
        let frame = pending.take().map(|(_, frame)| frame).unwrap_or_else(|| {
            Frame::next(move |_| {
                if let Some((y, _)) = pending.take() {
                    flush(y);
                }
            })
        });
        pending.set(Some((y, frame)));
    };
    let on_up = Callback::new(with!((persist) move |e: web::PointerEvent| {
        if drag.get().is_none_or(|drag| drag.pointer_id != e.pointer_id()) {
            return;
        }
        if let Some((y, _)) = pending.take() {
            flush(y);
        }
        let last = drag.take();
        // Not here: this is one of them.
        view::next_frame(move || listeners.set(Vec::new()));
        if let Some(last) = last.filter(|last| last.is_dragging) {
            is_resizing.set(false);
            if let Some(last_height) = last.last_height {
                persist.call(last_height);
            }
        }
    }));
    let on_pointer_down = Callback::new(move |e: PointerEvent| {
        if !is_resizable || e.button() != 0 {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        let start_height = height
            .get()
            .or_else(|| container.get().map(|container| container.get_bounding_client_rect().height()))
            .unwrap_or(COMPACT_VOICE_CALL_HEIGHT_MIN);
        drag.set(Some(Drag {
            pointer_id: e.pointer_id(),
            start_y: f64::from(e.client_y()),
            start_height,
            is_dragging: false,
            last_height: None,
        }));
        let window = dom::window();
        let end = |kind: &'static str| Listener::new(&window, kind, with!((on_up) move |e: web::PointerEvent| on_up.call(e)));
        listeners.set(vec![Listener::new(&window, "pointermove", on_move), end("pointerup"), end("pointercancel")]);
    });
    let on_key_down = Callback::new(move |e: KeyboardEvent| {
        let direction = match e.key().as_str() {
            "ArrowUp" => -1.0,
            "ArrowDown" => 1.0,
            _ => return,
        };
        if !is_resizable || e.alt_key() || e.ctrl_key() || e.meta_key() || e.shift_key() {
            return;
        }
        e.prevent_default();
        let from = height
            .get()
            .or_else(|| container.get().map(|container| container.get_bounding_client_rect().height()))
            .unwrap_or(COMPACT_VOICE_CALL_HEIGHT_MIN);
        persist.call(from + HEIGHT_STEP * direction);
    });
    CompactResize { height: height.get().filter(|_| is_resizable), max_height: limit, is_resizing: resizing, on_pointer_down, on_key_down }
}

#[component]
pub fn ResizeHandle(resize: CompactResize, flx: &'static str, pill_flx: &'static str) -> Node {
    jsx! {
        <FocusRing offset={-2}>
            <div className={cx![styles::resizeHandle, call_styles::voiceChrome]} onPointerDown={resize.on_pointer_down}
                onKeyDown={resize.on_key_down} role="separator" aria-orientation="horizontal" aria-label={tr!("Resize call view")}
                aria-valuemin={COMPACT_VOICE_CALL_HEIGHT_MIN} aria-valuemax={resize.max_height}
                aria-valuenow={resize.height.unwrap_or(COMPACT_VOICE_CALL_HEIGHT_MIN)} tabIndex={0} data-flx={flx}>
                <div className={styles::resizePill} data-flx={pill_flx} />
            </div>
        </FocusRing>
    }
}
