//! Live call diagnostics for the Troubleshooting section (R33): the voice
//! lines of the classic `debug_page`, sent as event `audio.diagnostics`
//! {lines} once a second while the section is open
//! (`audio.diagnostics.watch {on}`). Video sending statistics belong to the
//! voice area's own screens.

use super::super::media;
use super::super::Core;
use crate::media::NetworkStats;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, Outgoing};
use serde_json::{json, Value};
use std::cell::Cell;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);

thread_local! {
    /// Watching since; None when the section is closed.
    static WATCH: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("audio.diagnostics.watch", watch);
}

fn watch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| ApiError::field("on", "`on` is missing"))?;
    WATCH.with(|w| w.set(on.then(Instant::now)));
    LAST.with(|l| l.set(None));
    if on {
        send(core);
    }
    Ok(json!({}))
}

pub(super) fn tick(core: &mut Core) {
    if WATCH.with(Cell::get).is_none() {
        return;
    }
    if LAST.with(Cell::get).is_some_and(|last| last.elapsed() < EVERY) {
        return;
    }
    send(core);
}

fn send(core: &Core) {
    LAST.with(|l| l.set(Some(Instant::now())));
    // Never opens the sound devices just to show statistics.
    let stats = media::if_engine(|engine| engine.is_active().then(|| engine.network_stats())).flatten();
    let lines = stats.as_ref().map(lines).unwrap_or_default();
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("audio.diagnostics", json!({ "lines": lines })).to_json());
    // Keep the page's once-a-second refresh going while it watches.
    core.repaint_context().request_repaint_after(EVERY);
}

fn lines(stats: &NetworkStats) -> Vec<String> {
    let mut lines = vec![
        format!("Packets sent: {}   Received: {}", stats.sent_packets, stats.received_packets),
        format!(
            "Rejected: {}   Input drops: {}   Playback drops: {}",
            stats.rejected_packets, stats.dropped_capture_frames, stats.dropped_playback_frames
        ),
        format!(
            "Late frames: {}   Reordered: {}   Concealed: {}",
            stats.late_voice_frames, stats.reordered_voice_frames, stats.concealed_voice_frames
        ),
        stats
            .receive_target_ms
            .map(|ms| format!("Highest current receive target: {ms} ms"))
            .unwrap_or_else(|| "Receive target: waiting for a speaker".into()),
        format!(
            "Automatic adjustment: {} held frames · {} quiet intervals omitted",
            stats.adaptive_held_frames, stats.adaptive_quiet_skips
        ),
    ];
    for (label, timing) in [("Microphone", stats.input_timing), ("Speakers", stats.output_timing)] {
        lines.push(match timing {
            Some(timing) => format!(
                "{label}: {:.2} ms shared audio period (default {:.2} ms); device buffer {:.2} ms",
                timing.period_ms, timing.default_period_ms, timing.buffer_ms
            ),
            None => format!("{label}: compatibility audio driver; device timing unavailable"),
        });
    }
    lines.push(
        if stats.tcp_active {
            "Voice connected through TCP fallback. UDP recovery probes continue."
        } else if stats.udp_reachable {
            "UDP reachable"
        } else if stats.udp_recovery_remaining_ms.is_some() {
            "Voice is reconnecting. Disconnecting cancels recovery. If the connection does not return, join the room again."
        } else if stats.udp_probe_timed_out {
            "UDP probe timed out. Check the host and firewall."
        } else {
            "UDP status pending."
        }
        .to_owned(),
    );
    lines.push("Relay RTT excludes microphone capture, encoding and playback delay.".to_owned());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_follow_the_classic_page() {
        let stats = NetworkStats { sent_packets: 5, udp_reachable: true, ..NetworkStats::default() };
        let lines = lines(&stats);
        assert!(lines[0].starts_with("Packets sent: 5"));
        assert!(lines.iter().any(|l| l == "UDP reachable"));
        assert!(lines.iter().any(|l| l.starts_with("Speakers: compatibility audio driver")));
    }
}
