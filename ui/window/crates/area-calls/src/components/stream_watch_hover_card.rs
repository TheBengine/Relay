// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/StreamWatchHoverCard.tsx; the small variant is the one of area-profiles

use crate::hooks::stream_preview::StreamPreview;
use base::tr;
use css::StreamWatchHoverCard as styles;
use icons::{MonitorPlayIcon, PlusIcon, Weight};
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `on_add_stream` with how many are watched already.
#[component]
pub fn StreamWatchHoverCard(
    preview: StreamPreview,
    watch_label: Str,
    watch_disabled: bool,
    is_watching: bool,
    is_submitting: bool,
    on_watch: Callback,
    on_preview_click: Callback,
    on_add_stream: Option<(usize, Callback)>,
) -> Node {
    let hover_label = if is_watching { tr!("Watching stream") } else { tr!("Watch stream") };
    let click = move |event: MouseEvent| {
        event.stop_propagation();
        on_preview_click.run();
    };
    let key_down = with!((on_watch) move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            event.stop_propagation();
            if !watch_disabled || is_watching {
                on_watch.run();
            }
        }
    });
    let stops = |run: Callback| move |event: MouseEvent| {
        event.stop_propagation();
        run.run();
    };
    let picture = match (&preview.url, preview.is_loading) {
        (Some(url), _) => jsx! {
            <img src={url} alt={tr!("Stream preview")} className={styles::previewImage} data-flx="voice.stream-watch-hover-card.preview-image" />
        },
        (None, is_loading) => jsx! {
            <div className={styles::previewFallback} data-flx="voice.stream-watch-hover-card.preview-fallback">
                {if is_loading { jsx! { <Spinner size={SpinnerSize::Small} /> } } else { jsx! { <>{tr!("No preview yet")}</> } }}
            </div>
        },
    };
    let icon = jsx! {
        <MonitorPlayIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="voice.stream-watch-hover-card.monitor-play-icon--2" />
    };
    let plus = jsx! { <PlusIcon weight={Weight::Bold} size={rem_from_px(18.0)} data-flx="voice.stream-watch-hover-card.plus-icon" /> };
    jsx! {
        <div className={cx![styles::card, styles::variantList]} data-flx="voice.stream-watch-hover-card.card">
            <div className={cx![styles::preview, styles::previewList, styles::previewClickable]} role="button" tabIndex={0}
                onClick={click} onKeyDown={key_down} aria-label={&hover_label} data-flx="voice.stream-watch-hover-card.preview">
                {picture}
                <div className={styles::previewHoverOverlay} data-flx="voice.stream-watch-hover-card.preview-hover-overlay">
                    <span className={styles::previewHoverText} data-flx="voice.stream-watch-hover-card.preview-hover-text">{&hover_label}</span>
                </div>
            </div>
            <div className={styles::actionRow} data-flx="voice.stream-watch-hover-card.action-row">
                <div className={styles::actionButtons} data-flx="voice.stream-watch-hover-card.action-buttons">
                    <Button fitContainer leftIcon={icon} onClick={stops(on_watch.clone())} disabled={watch_disabled} submitting={is_submitting}
                        className={styles::listButton} data-flx="voice.stream-watch-hover-card.list-button.watch">
                        {watch_label}
                    </Button>
                    {on_add_stream.map(|(count, add)| jsx! {
                        <Tooltip text={tr!("{count, plural, one {Keep watching # stream and add this one} other {Keep watching # streams and add this one}}", count)}>
                            <Button square variant={ButtonVariant::Secondary} icon={plus} onClick={stops(add)} aria-label={tr!("Add stream")}
                                data-flx="voice.stream-watch-hover-card.list-button.add-stream" />
                        </Tooltip>
                    })}
                </div>
                {(!is_watching).then(|| jsx! {
                    <div className={styles::protipRow} data-flx="voice.stream-watch-hover-card.protip-row">
                        <span className={styles::protipText} data-flx="voice.stream-watch-hover-card.protip-text">
                            {tr!("Double-click someone to watch their stream.")}
                        </span>
                    </div>
                })}
            </div>
        </div>
    }
}
