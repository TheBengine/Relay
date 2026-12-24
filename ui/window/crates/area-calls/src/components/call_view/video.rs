// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/OwnStreamPreviewState.ts and `VideoTrack` of @livekit/components-react

use super::tracks::TrackRef;
use crate::relay::frame_tracks::frame_tracks;
use crate::relay::participants::relay_stream_key;
use view::prelude::*;
use view::web::{HtmlCanvasElement, HtmlVideoElement, MediaStream};

const WINDOW_FOCUS_LOSS_DEBOUNCE_MS: i32 = 800;
/// `STREAM_PREVIEW_MAX_DIMENSION_PX`
const FROZEN_FRAME_MAX_DIMENSION_PX: f64 = 640.0;

/// Plays the pictures Relay decodes. `on_frame`: the first one is shown.
#[component]
pub fn VideoTrack(track: TrackRef, video: Ref<Option<HtmlVideoElement>>, on_frame: Callback, class_name: Option<Str>) -> Node {
    let element = use_ref(|| None::<web::Element>);
    let stream_key = relay_stream_key(track.participant.user, track.source);
    let size = use_state(|| None::<bool>);
    use_layout_effect(stream_key.clone(), move || {
        let shown = element.get().and_then(|element| element.dyn_into::<HtmlVideoElement>().ok());
        video.set(shown.clone());
        let listeners = shown.map(|shown| {
            // As the attribute alone does not do it, the sound is turned off here.
            shown.set_muted(true);
            if let Some((track, stream)) = frame_tracks().track(&stream_key).zip(MediaStream::new().ok()) {
                stream.add_track(&track);
                shown.set_src_object(Some(&stream));
                if let Ok(playing) = shown.play() {
                    view::spawn(async move {
                        // Refused when the picture goes away before it starts.
                        let _ = wasm_bindgen_futures::JsFuture::from(playing).await;
                    });
                }
            }
            let seen = with!((shown) move |_: web::Event| {
                if shown.video_width() > 0 {
                    size.set(Some(shown.video_width() >= shown.video_height()));
                    on_frame.run();
                }
            });
            ["loadeddata", "playing", "resize"].map(|kind| Listener::new(&shown, kind, seen.clone()))
        });
        Cleanup::new(move || {
            drop(listeners);
            if let Some(shown) = video.replace(None) {
                shown.set_src_object(None);
            }
        })
    });
    jsx! {
        <video ref={element} className={cx!["lk-participant-media-video", class_name]} autoPlay={true} playsInline={true}
            data-lk-local-participant={if track.participant.is_local { "true" } else { "false" }} data-lk-source={track.source.name()}
            data-lk-orientation={if size.get() == Some(false) { "portrait" } else { "landscape" }}
            data-flx="voice.voice-participant-tile.media-node.video-track"></video>
    }
}

pub fn use_window_focus() -> bool {
    let focused = use_state(|| dom::document().has_focus().unwrap_or(true));
    use_effect((), move || {
        let window = dom::window();
        [("focus", true), ("blur", false)].map(|(kind, now)| Listener::new(&window, kind, move |_: web::Event| focused.set(now))).into_iter().collect::<Vec<_>>()
    });
    focused.get()
}

fn capture_frozen_frame(video: &HtmlVideoElement) -> Option<Str> {
    let (width, height) = (f64::from(video.video_width()), f64::from(video.video_height()));
    if width == 0.0 || height == 0.0 {
        return None;
    }
    let scale = (FROZEN_FRAME_MAX_DIMENSION_PX / width.max(height)).min(1.0);
    let (width, height) = ((width * scale).round().max(1.0), (height * scale).round().max(1.0));
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(width as u32);
    canvas.set_height(height as u32);
    let context: web::CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    context.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, width, height).ok()?;
    canvas.to_data_url_with_type_and_encoder_options("image/jpeg", &0.72.into()).ok().map(Into::into)
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct OwnPreview {
    pub is_paused: bool,
    pub frozen_frame_url: Option<Str>,
}

/// The picture of our own screen stands still while another window is in front.
pub fn use_own_screen_share_preview(is_own_screen_share: bool, pause_on_unfocus: bool, video: Ref<Option<HtmlVideoElement>>) -> OwnPreview {
    let is_focused = use_window_focus();
    let settled = use_state(|| is_focused);
    use_effect(is_focused, move || {
        if is_focused {
            settled.set(true);
            return None;
        }
        Some(Timer::after(WINDOW_FOCUS_LOSS_DEBOUNCE_MS, move || settled.set(false)))
    });
    let preview = use_state(OwnPreview::default);
    let was_focused = use_ref(|| is_focused);
    use_layout_effect((is_own_screen_share, pause_on_unfocus, settled.get()), move || {
        let now = settled.get();
        let before = was_focused.replace(now);
        if !is_own_screen_share || !pause_on_unfocus || (!before && now) {
            preview.set(OwnPreview::default());
        } else if before && !now {
            let frozen_frame_url = video.get().and_then(|video| capture_frozen_frame(&video));
            preview.set(OwnPreview { is_paused: true, frozen_frame_url });
        }
    });
    preview.get()
}
