// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/MediaProgressBar.tsx

use super::seek_utils::{
    clamp_percentage, effective_media_duration, seek_percentage_from_client_x, step_playhead_prediction, BufferedSpan,
};
use base::time::duration as format_duration;
use base::tr;
use css::MediaProgressBar as styles;
use ui::components::slider::SliderTooltipPortal;
use view::prelude::*;
use view::web::{DomRect, HtmlMediaElement};

const PLAYHEAD_CSS_PROPERTY: &str = "--media-progress-value";
const KEY_STEP: f64 = 5.0;

/// Percentages wait here for the next frame; only the last one counts.
#[derive(Clone, Copy)]
struct OncePerFrame {
    waiting: Ref<Option<f64>>,
    frame: Ref<Option<Frame>>,
}
impl OncePerFrame {
    fn ask(self, percentage: f64, tell: Callback<f64>) {
        let asked = self.waiting.replace(Some(percentage)).is_some();
        if !asked {
            self.frame.set(Some(Frame::next(move |_| {
                if let Some(percentage) = self.waiting.take() {
                    tell.call(percentage);
                }
            })));
        }
    }
    fn flush(self, tell: Option<&Callback<f64>>) {
        self.frame.take();
        if let Some((percentage, tell)) = self.waiting.take().zip(tell) {
            tell.call(percentage);
        }
    }
}
fn use_once_per_frame() -> OncePerFrame {
    let once = OncePerFrame { waiting: use_ref(|| None), frame: use_ref(|| None) };
    use_effect((), move || move || once.flush(None));
    once
}

/// The bar one can pull to another place.
#[component]
pub fn MediaProgressBar(
    progress: f64,
    buffered: Vec<BufferedSpan>,
    current_time: f64,
    duration: f64,
    on_seek: Callback<f64>,
    on_seek_preview: Option<Callback<f64>>,
    on_seek_start: Option<Callback>,
    on_seek_end: Option<Callback>,
    on_seek_hover: Option<Callback<f64>>,
    on_seek_hover_end: Option<Callback>,
    preview_thumbnail: Node,
    preview_thumbnail_width: Option<f64>,
    preview_portal_root: Option<HtmlElement>,
    class_name: Option<Str>,
    compact: bool,
    media: Ref<Option<HtmlMediaElement>>,
    is_playing: bool,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let anchor = use_ref(|| None::<HtmlElement>);
    let dragging = use_state(|| false);
    let is_dragging = dragging.get();
    let hover = use_state(|| None::<f64>);
    let hover_time = use_state(|| Str::from("0:00"));
    let rect = use_ref(|| None::<DomRect>);
    let active_pointer = use_ref(|| None::<i32>);
    let last_seek = use_ref(|| clamp_percentage(progress));
    let previews = use_once_per_frame();
    let hovers = use_once_per_frame();

    let percentage_at = move |x: f64| {
        let known = rect.get().or_else(|| container.get().map(|container| container.get_bounding_client_rect()));
        rect.set(known.clone());
        known.map_or(0.0, |rect| seek_percentage_from_client_x(x, rect.left(), rect.width()))
    };
    let show_hover = move |percentage: f64| {
        let percentage = clamp_percentage(percentage);
        hover.set(Some(percentage));
        hover_time.set(format_duration(if duration > 0.0 { percentage / 100.0 * duration } else { 0.0 }).into());
    };
    let preview = with!((on_seek_preview) move |percentage: f64| {
        let percentage = clamp_percentage(percentage);
        last_seek.set(percentage);
        show_hover(percentage);
        if let Some(tell) = &on_seek_preview {
            previews.ask(percentage, tell.clone());
        }
    });
    let finish = Callback::new(with!((preview, on_seek_preview, on_seek) move |e: PointerEvent| {
        if active_pointer.get() != Some(e.pointer_id()) {
            return;
        }
        e.prevent_default();
        preview(percentage_at(dom::client_x(&e)));
        previews.flush(on_seek_preview.as_ref());
        on_seek.call(last_seek.get());
        active_pointer.set(None);
        let _ = e.current_target().release_pointer_capture(e.pointer_id());
        dragging.set(false);
        if e.pointer_type() == "touch" {
            hover.set(None);
        }
        rect.set(None);
        if let Some(told) = &on_seek_end {
            told.run();
        }
    }));

    let shown = clamp_percentage(hover.get().filter(|_| is_dragging).unwrap_or(progress));
    let shown_time = if duration > 0.0 { shown / 100.0 * duration } else { current_time };
    let committed = use_ref(|| (shown, duration));
    let write = move |percentage: f64| {
        if let Some(container) = container.get() {
            let _ = container.style().set_property(PLAYHEAD_CSS_PROPERTY, &format!("{percentage}%"));
        }
    };
    use_layout_effect(Always, move || {
        committed.set((shown, duration));
        write(shown);
    });
    let predicts = is_playing && !is_dragging;
    let run = use_ref(|| None::<Frame>);
    let predicted = use_ref(|| None::<f64>);
    let before = use_ref(|| None::<f64>);
    use_effect(predicts, move || {
        let media = media.get().filter(|_| predicts)?;
        let start = Callback::new(move |()| {
            predicted.set(None);
            before.set(None);
            run.set(Some(Frame::each(with!((media) move |now| {
                let elapsed = before.replace(Some(now)).map_or(0.0, |before| (now - before) / 1000.0);
                let at = step_playhead_prediction(predicted.get(), media.current_time(), elapsed, media.playback_rate());
                predicted.set(Some(at));
                let whole = effective_media_duration(Some(&media), committed.get().1);
                if whole > 0.0 {
                    write(clamp_percentage(at / whole * 100.0));
                }
                true
            }))));
        });
        if !dom::document().hidden() {
            start.run();
        }
        let listener = Listener::new(&dom::document(), "visibilitychange", move |_: web::Event| {
            if dom::document().hidden() {
                run.take();
                write(committed.get().0);
            } else if run.with(Option::is_none) {
                start.run();
            }
        });
        Some(Cleanup::new(move || {
            drop(listener);
            run.take();
            write(committed.get().0);
        }))
    });

    let thumbnail_width = preview_thumbnail_width.map(px);
    let content = Callback::new(move |_: f64| jsx! {
        <div className={styles::tooltipPreviewContent} data-flx="voice.media-player.media-progress-bar.tooltip-content">
            {(!preview_thumbnail.is_empty()).then(|| jsx! {
                <div
                    className={styles::tooltipThumbnail}
                    style={style! { "--media-progress-tooltip-thumbnail-width" => thumbnail_width.clone() }}
                    data-flx="voice.media-player.media-progress-bar.tooltip-thumbnail"
                >
                    {preview_thumbnail.clone()}
                </div>
            })}
            <div className={styles::tooltipTime} data-flx="voice.media-player.media-progress-bar.tooltip-time">{hover_time.get()}</div>
        </div>
    });
    jsx! {
        <div
            ref={container}
            className={cx![styles::container, (compact, styles::compact), (is_dragging, styles::isDragging), class_name]}
            onPointerDown={with!((preview, on_seek_preview) move |e: PointerEvent| {
                if e.pointer_type() == "mouse" && e.button() != 0 {
                    return;
                }
                e.prevent_default();
                rect.set(None);
                active_pointer.set(Some(e.pointer_id()));
                let _ = e.current_target().set_pointer_capture(e.pointer_id());
                dragging.set(true);
                if let Some(told) = &on_seek_start {
                    told.run();
                }
                preview(percentage_at(dom::client_x(&e)));
                previews.flush(on_seek_preview.as_ref());
            })}
            onPointerMove={move |e: PointerEvent| {
                let percentage = percentage_at(dom::client_x(&e));
                if active_pointer.get() == Some(e.pointer_id()) {
                    e.prevent_default();
                    preview(percentage);
                } else if e.pointer_type() != "touch" {
                    show_hover(percentage);
                    if let Some(tell) = &on_seek_hover {
                        hovers.ask(percentage, tell.clone());
                    }
                }
            }}
            onPointerUp={finish.clone()}
            onPointerCancel={finish}
            onPointerLeave={move || {
                if !dragging.get() {
                    hover.set(None);
                    rect.set(None);
                    hovers.flush(None);
                    if let Some(told) = &on_seek_hover_end {
                        told.run();
                    }
                }
            }}
            onKeyDown={move |e: KeyboardEvent| {
                let next = match e.key().as_str() {
                    _ if duration == 0.0 => return,
                    "ArrowLeft" => clamp_percentage(progress - KEY_STEP),
                    "ArrowRight" => clamp_percentage(progress + KEY_STEP),
                    "Home" => 0.0,
                    "End" => 100.0,
                    _ => return,
                };
                e.prevent_default();
                if let Some(tell) = &on_seek_preview {
                    tell.call(next);
                }
                on_seek.call(next);
            }}
            role="slider"
            aria-label={tr!("Media progress")}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={shown.round()}
            aria-valuetext={format_duration(shown_time)}
            tabIndex={0}
            data-playhead-predicted={predicts.then_some("true")}
            data-flx="voice.media-player.media-progress-bar.container.key-down"
        >
            <div className={styles::track} data-flx="voice.media-player.media-progress-bar.track">
                {buffered.iter().enumerate().map(|(index, span)| jsx! {
                    <div
                        key={index}
                        className={styles::buffered}
                        style={style! { "left" => format!("{}%", span.offset * 100.0), "width" => format!("{}%", span.span * 100.0) }}
                        data-flx="voice.media-player.media-progress-bar.buffered"
                    />
                }).collect::<Vec<_>>()}
                <div className={styles::fill} data-flx="voice.media-player.media-progress-bar.fill" />
            </div>
            <div className={styles::thumb} data-flx="voice.media-player.media-progress-bar.thumb" />
            {hover.get().map(|percentage| jsx! {
                <div
                    ref={anchor}
                    className={styles::tooltipAnchor}
                    style={style! { "left" => format!("{percentage}%") }}
                    aria-hidden="true"
                    data-flx="voice.media-player.media-progress-bar.tooltip-anchor"
                />
            })}
            <SliderTooltipPortal
                showTooltip={hover.get().is_some()}
                shouldRender={true}
                value={hover.get().unwrap_or(0.0)}
                onValueRender={content}
                thumb={anchor}
                portalRoot={preview_portal_root}
            />
        </div>
    }
}
