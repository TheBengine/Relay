// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/voice_connection_status/{VoiceDetailsPopout,EndpointCopyBadge}.tsx

// Relay's engine measures its line by itself (see `RelayConnectionLine`) and tells this popout nothing. So the present
// window shows "Measuring…", no graph, nobody in the call and no traffic here, and so does this one.

use crate::engine::connection::connection;
use base::{time, tr};
use css::VoiceConnectionStatus as styles;
use icons::{CaretDownIcon, LockSimpleIcon, Weight, XIcon};
use ::state::user::locale_utils::get_formatting_locale;
use ui::commands::text_copy_commands;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::FocusRing;
use ui_base::motion::{self, AnimatePresence, Ease, Initial, Transition};
use ui_base::scroller::Scroller;
use ui_base::target;
use view::prelude::*;

/// "0 kb/s", as the browser writes units.
fn format_unit(value: f64, unit: &str) -> String {
    let options = format!(r#"{{"style":"unit","unit":"{unit}","unitDisplay":"short","maximumFractionDigits":0}}"#);
    time::local_number(value, &get_formatting_locale(), &options)
}

#[component]
fn PopoutStatsSection(title: Str, children: Node) -> Node {
    jsx! {
        <div className={styles::popoutStatsSection} data-flx="voice.voice-connection-status.popout-stats-section">
            <div className={styles::popoutStatsSectionTitle} data-flx="voice.voice-connection-status.popout-stats-section-title">{title}</div>
            <div className={styles::popoutStatsSectionRows} data-flx="voice.voice-connection-status.popout-stats-section-rows">{children}</div>
        </div>
    }
}

#[component]
fn PopoutStatRow(label: Str, children: Node) -> Node {
    jsx! {
        <div className={styles::popoutStatRow} data-flx="voice.voice-connection-status.popout-stat-row">
            <span className={styles::popoutStatLabel} data-flx="voice.voice-connection-status.popout-stat-label">{label}</span>
            <div className={styles::popoutStatValue} data-flx="voice.voice-connection-status.popout-stat-value">{children}</div>
        </div>
    }
}

#[component]
fn AdvancedStatsAccordion(title: Str, children: Node) -> Node {
    let expanded = use_state(|| false);
    let is_expanded = expanded.get();
    let content_id = format!("{}-advanced-stats-content", use_id());
    let reduced = accessibility().use_reduced_motion();
    let transition = if reduced { Transition::none() } else { Transition::tween(0.24).ease(Ease::EaseOut) };
    let open = || target! { "height" => "auto", "opacity" => 1 };
    let shut = || if reduced { open() } else { target! { "height" => 0, "opacity" => 0 } };
    jsx! {
        <div className={styles::detailedStatsAccordion} data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-accordion">
            <FocusRing offset={-2} data-flx="voice.voice-connection-status.advanced-stats-accordion.focus-ring">
                <button type="button" className={styles::detailedStatsButton} aria-expanded={is_expanded} aria-controls={&content_id}
                    onClick={move |_: MouseEvent| expanded.update(|expanded| *expanded = !*expanded)}
                    data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-button">
                    <span className={styles::detailedStatsButtonText}
                        data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-button-text">{title}</span>
                    <motion::Span className={styles::detailedStatsCaret} aria-hidden="true"
                        animate={target! { "rotate" => if is_expanded { 180 } else { 0 } }} transition={transition.clone()}
                        data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-caret">
                        <CaretDownIcon weight={Weight::Bold} className={styles::iconSmall}
                            data-flx="voice.voice-connection-status.advanced-stats-accordion.icon-small" />
                    </motion::Span>
                </button>
            </FocusRing>
            <AnimatePresence initial={false}>
                {is_expanded.then(|| jsx! {
                    <motion::Div key="advanced-stats" id={&content_id} className={styles::detailedStatsContent}
                        initial={Initial::from(shut())} animate={open()} exit={shut()} transition={transition}
                        data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-content">
                        <div className={styles::detailedStatsInner}
                            data-flx="voice.voice-connection-status.advanced-stats-accordion.advanced-stats-inner">{children}</div>
                    </motion::Div>
                })}
            </AnimatePresence>
        </div>
    }
}

#[component]
fn EndpointCopyBadge(endpoint: Str) -> Node {
    let copy = with!((endpoint) move || {
        let endpoint = endpoint.clone();
        view::spawn(async move {
            text_copy_commands::copy(&endpoint, false).await;
        });
    });
    jsx! {
        <FocusRing offset={-2} data-flx="voice.voice-connection-status.endpoint-copy-badge.focus-ring">
            <div className={styles::endpointBadge} role="button" tabIndex={0} aria-label={tr!("Copy endpoint")}
                onClick={with!((copy) move |e: MouseEvent| {
                    e.stop_propagation();
                    copy();
                })}
                onKeyDown={move |e: KeyboardEvent| if is_keyboard_activation_key(&e.key()) {
                    e.prevent_default();
                    e.stop_propagation();
                    copy();
                }}
                data-flx="voice.voice-connection-status.endpoint-copy-badge.endpoint-badge.copy-endpoint">
                <LockSimpleIcon weight={Weight::Fill} className={styles::lockIcon} data-flx="voice.voice-connection-status.endpoint-copy-badge.lock-icon" />
                <span className={styles::endpointBadgeText} data-flx="voice.voice-connection-status.endpoint-copy-badge.endpoint-badge-text">
                    {&endpoint}
                </span>
            </div>
        </FocusRing>
    }
}

/// Host and port of an address; what is none stays as it is.
fn strip_endpoint(endpoint: &str) -> String {
    let Some((_, rest)) = endpoint.split_once("://") else { return endpoint.to_owned() };
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.rsplit('@').next().unwrap_or(host).to_owned()
}

/// The seconds of this call, counted while it is looked at.
fn use_call_duration() -> f64 {
    let ticks = use_state(|| 0_u32);
    use_effect((), move || {
        let timer = Timer::every(1000, move || ticks.update(|ticks| *ticks = ticks.wrapping_add(1)));
        move || drop(timer)
    });
    let _ = ticks.get();
    connection().with(|call| call.since).map_or(0.0, |since| ((time::now() - since) / 1000.0).floor())
}

/// `VoiceDetailsPopout`
#[component]
pub fn VoiceDetailsPopout(on_close: Callback, hide_header: bool) -> Node {
    let duration = use_call_duration();
    let endpoint = connection().with(|call| call.endpoint.clone()).filter(|endpoint| !endpoint.is_empty());
    let no_traffic = || format_unit(0.0, "kilobit-per-second");
    let no_loss = "0%";
    jsx! {
        <div className={styles::popoutContainer} data-flx="voice.voice-connection-status.voice-details-popout.popout-container">
            {(!hide_header).then(|| jsx! {
                <div className={styles::popoutHeader} data-flx="voice.voice-connection-status.voice-details-popout.popout-header">
                    <span className={styles::popoutTitle} data-flx="voice.voice-connection-status.voice-details-popout.popout-title">
                        {tr!("Voice connection")}
                    </span>
                    <FocusRing offset={-2} data-flx="voice.voice-connection-status.voice-details-popout.focus-ring">
                        <button type="button" className={styles::popoutCloseButton} onClick={with!((on_close) move |_: MouseEvent| on_close.run())}
                            aria-label={tr!("Close")} data-flx="voice.voice-connection-status.voice-details-popout.popout-close-button">
                            <XIcon weight={Weight::Bold} className={styles::iconSmall} data-flx="voice.voice-connection-status.voice-details-popout.icon-small" />
                        </button>
                    </FocusRing>
                </div>
            })}
            <Scroller className={styles::popoutBodyScroller} contentClassName={styles::popoutBodyContent}
                data-flx="voice.voice-connection-status.voice-details-popout.body-scroller">
                <div className={styles::popoutStats} data-flx="voice.voice-connection-status.voice-details-popout.popout-stats">
                    <PopoutStatsSection title={tr!("Session")}>
                        <PopoutStatRow label={tr!("Current ping:")}>{tr!("Measuring…")}</PopoutStatRow>
                        <PopoutStatRow label={tr!("Duration:")}>{time::duration(duration)}</PopoutStatRow>
                        <PopoutStatRow label={tr!("Participants:")}>"0"</PopoutStatRow>
                        {endpoint.map(|endpoint| jsx! {
                            <PopoutStatRow label={tr!("Endpoint:")}><EndpointCopyBadge endpoint={strip_endpoint(&endpoint)} /></PopoutStatRow>
                        })}
                    </PopoutStatsSection>
                    <AdvancedStatsAccordion title={tr!("Advanced")}>
                        <PopoutStatsSection title={tr!("Bandwidth")}>
                            <PopoutStatRow label={tr!("Send:")}>{no_traffic()}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Receive:")}>{no_traffic()}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Audio send:")}>{no_traffic()}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Audio receive:")}>{no_traffic()}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Video send:")}>{no_traffic()}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Video receive:")}>{no_traffic()}</PopoutStatRow>
                        </PopoutStatsSection>
                        <PopoutStatsSection title={tr!("Network")}>
                            <PopoutStatRow label={tr!("Audio packet loss:")}>{no_loss}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Video packet loss:")}>{no_loss}</PopoutStatRow>
                            <PopoutStatRow label={tr!("Jitter:")}>{format_unit(0.0, "millisecond")}</PopoutStatRow>
                        </PopoutStatsSection>
                    </AdvancedStatsAccordion>
                </div>
            </Scroller>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints() {
        for (given, shown) in [("wss://relay.invalid", "relay.invalid"), ("wss://a.b:7880/rtc?x=1", "a.b:7880"), ("plain:1", "plain:1")] {
            assert_eq!(strip_endpoint(given), shown);
        }
    }
}
