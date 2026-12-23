// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/MediaVerticalVolumeControl.tsx

use super::media_volume_control::{volume_after_key, volume_icon};
use base::tr;
use css::MediaVerticalVolumeControl as styles;
use icons::{Icon, Weight};
use state::user::locale_utils::get_formatting_locale;
use ui::components::slider::Slider;
use ui::theme::rem_from_px;
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui::FocusRing;
use ui_base::overlay::use_portal_host;
use view::prelude::*;

const POPOUT_GAP: f64 = 8.0;
const CLOSE_DELAY_MS: i32 = 200;

/// The speaker with the slider that stands above it while the pointer is there.
#[component]
pub fn MediaVerticalVolumeControl(
    volume: f64,
    is_muted: bool,
    on_volume_change: Callback<f64>,
    on_toggle_mute: Callback,
    class_name: Option<Str>,
) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let hovered = use_state(|| false);
    let dragging = use_state(|| false);
    let close_timer = use_ref(|| None::<Timer>);
    /// Top, left and width of the speaker.
    type At = (f64, f64, f64);
    let at = use_state(|| None::<At>);
    let host = use_portal_host();
    let target = use_state(|| Some(dom::body().unchecked_into::<web::Element>()));
    use_effect(host.clone(), move || {
        let update = move || {
            let around = dom::document().fullscreen_element();
            let around = around.filter(|around| button.get().is_some_and(|button| around.contains(Some(&button))));
            target.set(host.clone().map(Into::into).or(around).or_else(|| Some(dom::body().into())));
        };
        update();
        Listener::new(&dom::document(), "fullscreenchange", move |_: web::Event| update())
    });
    let shown = if is_muted { 0.0 } else { volume };
    let is_open = hovered.get() || dragging.get();
    let measure = move || {
        if let Some(button) = button.get() {
            let rect = button.get_bounding_client_rect();
            at.set(Some((rect.top(), rect.left(), rect.width())));
        }
    };
    use_layout_effect((is_open, target.get()), move || {
        if is_open {
            measure();
        }
    });
    use_effect(is_open, move || {
        is_open.then(|| {
            let listeners = [
                Listener::new(&dom::window(), "resize", move |_: web::Event| measure()),
                Listener::with(&dom::window(), "scroll", Listen::CAPTURE, move |_: web::Event| measure()),
            ];
            Cleanup::new(move || drop(listeners))
        })
    });
    let cancel_close = move || drop(close_timer.take());
    let schedule_close = move || {
        if !dragging.get() {
            close_timer.set(Some(Timer::after(CLOSE_DELAY_MS, move || {
                if !dragging.get() {
                    hovered.set(false);
                }
            })));
        }
    };
    use_effect((), move || cancel_close);
    let label = if is_muted { tr!("Unmute") } else { tr!("Mute") };
    let popout = at.get().zip(target.get()).filter(|_| is_open).map(|((top, left, width), target)| {
        let content = jsx! {
            <div
                role="group"
                className={styles::popout}
                style={style! {
                    "position" => "fixed",
                    "top" => px(top - POPOUT_GAP),
                    "left" => px(left),
                    "width" => px(width),
                    "transform" => "translateY(-100%)",
                    "z-index" => "var(--z-index-popout, 3000)",
                }}
                onMouseEnter={cancel_close}
                onMouseLeave={schedule_close}
                data-flx="voice.media-player.media-vertical-volume-control.popout"
            >
                <div className={styles::sliderHost} data-flx="voice.media-player.media-vertical-volume-control.slider-host">
                    <Slider
                        defaultValue={shown * 100.0}
                        factoryDefaultValue={100.0}
                        minValue={0.0}
                        maxValue={100.0}
                        step={1.0}
                        value={shown * 100.0}
                        vertical={true}
                        ariaLabel={tr!("Volume")}
                        ariaValueText={Str::from(format_rounded_percentage(&get_formatting_locale(), (shown * 100.0).round()))}
                        onValueChange={with!((on_volume_change) move |next: f64| on_volume_change.call((next / 100.0).clamp(0.0, 1.0)))}
                        onPointerInteractionChange={move |is_held: bool| {
                            if is_held {
                                cancel_close();
                                hovered.set(true);
                            }
                            dragging.set(is_held);
                        }}
                        stopEventPropagation={true}
                        className={styles::volumeSlider}
                    />
                </div>
            </div>
        };
        portal(content, &target)
    });
    jsx! {
        <div
            className={cx![styles::container, class_name]}
            role="group"
            aria-label={tr!("Volume control")}
            data-flx="voice.media-player.media-vertical-volume-control.container"
        >
            {popout}
            <FocusRing offset={-2.0}>
                <button
                    ref={button}
                    type="button"
                    onClick={with!((on_toggle_mute) move |e: MouseEvent| {
                        e.prevent_default();
                        e.stop_propagation();
                        on_toggle_mute.run();
                    })}
                    onKeyDown={move |e: KeyboardEvent| {
                        let Some(asked) = volume_after_key(&e.key(), volume) else { return };
                        e.prevent_default();
                        e.stop_propagation();
                        match asked {
                            Some(volume) => on_volume_change.call(volume),
                            None => on_toggle_mute.run(),
                        }
                    }}
                    onMouseEnter={move || {
                        cancel_close();
                        hovered.set(true);
                    }}
                    onMouseLeave={schedule_close}
                    className={styles::muteButton}
                    aria-label={label}
                    data-flx="voice.media-player.media-vertical-volume-control.mute-button.mute-click"
                >
                    <Icon
                        icon={volume_icon(volume, is_muted)}
                        size={rem_from_px(18.0)}
                        weight={Weight::Fill}
                        data-flx="voice.media-player.media-vertical-volume-control.icon"
                    />
                </button>
            </FocusRing>
        </div>
    }
}
