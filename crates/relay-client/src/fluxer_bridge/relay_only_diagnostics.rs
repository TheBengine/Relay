//! Live call diagnostics for the Troubleshooting section (R33): the voice
//! lines of the classic `debug_page`, sent as event `audio.diagnostics`
//! {lines} once a second while the section is open
//! (`audio.diagnostics.watch {on}`). Includes local screen sharing measurements.

use super::super::media;
use super::super::Core;
use crate::media::NetworkStats;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, Outgoing};
use serde_json::{json, Value};
use std::cell::Cell;
use std::time::{Duration, Instant};

type Reading = (Vec<String>, Option<(usize, usize, usize)>);
const EVERY: Duration = Duration::from_secs(1);

thread_local! {
    /// Watching since; None when the section is closed.
    static WATCH: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST_AUDIO: Cell<Option<NetworkStats>> = const { Cell::new(None) };
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST_READING: std::cell::RefCell<Option<Reading>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("audio.diagnostics.watch", watch);
}

fn watch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| ApiError::field("on", "`on` is missing"))?;
    WATCH.with(|w| w.set(on.then(Instant::now)));
    LAST.with(|l| l.set(None));
    LAST_AUDIO.with(|v| v.set(None));
    LAST_READING.with(|r| r.replace(None));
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

/// Which way this PC reaches the server in use. Asked off this thread every
/// few seconds, only while the section is open.
fn connection_line(core: &Core) -> Option<String> {
    use crate::connection_path::PathKind;
    use std::sync::Mutex;
    type Known = (String, Instant, Option<String>);
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let address = core.server_url(core.active_server()?)?.to_owned();
    if !crate::iroh_route::is_iroh(&address) {
        return None;
    }
    let mut known = KNOWN.lock().ok()?;
    let line = known.as_ref().filter(|(of, ..)| *of == address).and_then(|(.., line)| line.clone());
    let fresh = known.as_ref().is_some_and(|(of, at, _)| *of == address && at.elapsed() < Duration::from_secs(5));
    if !fresh {
        *known = Some((address.clone(), Instant::now(), line.clone()));
        std::thread::spawn(move || {
            let path = crate::iroh_route::path(&address).ok();
            let way = match path.as_ref().map(|path| path.kind) {
                Some(PathKind::Direct) => "direct",
                Some(PathKind::Relay) => "through a relay station, which can be slow",
                Some(PathKind::Turn) => "through Relay's station",
                _ => "not known yet",
            };
            let delay = path.and_then(|path| path.rtt_ms).map(|ms| format!(", {ms:.0} ms there and back"));
            let line = format!("Connection to the server: {way}{}", delay.unwrap_or_default());
            if let Ok(mut known) = KNOWN.lock() {
                if let Some(known) = known.as_mut().filter(|(of, ..)| *of == address) {
                    known.2 = Some(line);
                }
            }
        });
    }
    line
}

fn send(core: &Core) {
    LAST.with(|l| l.set(Some(Instant::now())));
    // Never opens the sound devices just to show statistics.
    let (stats, timing, unavailable) = media::if_engine(|engine| {
        let active = engine.is_active();
        (active.then(|| engine.network_stats()), engine.packet_timing(), active && engine.device_unavailable())
    }).unwrap_or_default();
    let mut lines = stats.as_ref().map(lines).unwrap_or_default();
    let previous = LAST_AUDIO.with(|v| v.replace(stats));
    if let (Some(before), Some(now)) = (previous, stats) {
        if let Some(advice) = recent_audio_drops(before, now) {
            lines.insert(0, advice.to_owned());
        }
    }
    if let Some(line) = connection_line(core) {
        lines.insert(0, line);
    }
    if unavailable {
        lines.insert(0, "A selected audio device is unavailable. Reconnect it or select another device in Voice and video. Relay keeps your choice.".into());
    }
    #[cfg(feature = "native-rtc")]
    if let Some(video) = super::super::voice::screen_diagnostics() {
        lines.extend(screen_lines(&video));
    }
    // Packet timing shares this event. Do not serialize or wake React on
    // unchanged readings, including an idle settings tab with no call.
    let reading = (lines, timing);
    if LAST_READING.with(|last| last.borrow().as_ref() != Some(&reading)) {
        let data = json!({ "lines": &reading.0, "timing": timing });
        LAST_READING.with(|last| last.replace(Some(reading)));
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("audio.diagnostics", data).to_json());
    }
    // Keep the page's once-a-second refresh going while it watches.
    core.repaint_context().request_repaint_after(EVERY);
}

#[cfg(feature = "native-rtc")]
fn screen_lines(video: &crate::capture::CaptureDiagnostics) -> Vec<String> {
    // No source title, process name, or window handle leaves the capture worker here.
    let mut result = vec![
        format!("Screen share · {}", video.video_codec),
        format!("Capture: {}×{} · {:.1} fps · {} queue drops",
            video.actual_width, video.actual_height, video.delivered_fps, video.dropped_frames),
    ];
    if let Some(ms) = video.hardware_latency_ms {
        result.push(format!("Encoder input to output: {ms:.1} ms (2 s mean)"));
    }
    if let Some(sent) = video.sent {
        result.push(format!("Sent: {}×{} · {:.1} fps", sent.width, sent.height, sent.fps));
    }
    if let Some(rate) = video.outbound_mbps {
        result.push(format!("Video upload: {rate:.2} Mbit/s"));
    }
    result
}

// Lifetime totals do not indicate a current fault. Ignore resets between
// calls and clear the advice as soon as the counters stop increasing.
fn recent_audio_drops(before: NetworkStats, now: NetworkStats) -> Option<&'static str> {
    let capture = now.dropped_capture_frames.checked_sub(before.dropped_capture_frames)?;
    let playback = now.dropped_playback_frames.checked_sub(before.dropped_playback_frames)?;
    match (capture > 0, playback > 0) {
        (true, true) => Some("Microphone and playback both dropped audio. Reduce local CPU load and check the audio devices."),
        (true, false) => Some("Microphone audio was dropped before sending. Check input processing and local CPU load."),
        (false, true) => Some("Playback dropped audio. Check the output device and try adaptive buffering."),
        (false, false) => None,
    }
}

#[test]
fn old_audio_drops_do_not_trigger_persistent_warnings() {
    let before = NetworkStats::default();
    let capture = NetworkStats { dropped_capture_frames: 10, ..before };
    let both = NetworkStats { dropped_playback_frames: 1, ..capture };
    assert!(recent_audio_drops(before, capture).unwrap().contains("Microphone"));
    assert!(recent_audio_drops(capture, both).unwrap().contains("Playback"));
    assert!(recent_audio_drops(before, both).unwrap().contains("both"));
    assert!(recent_audio_drops(both, both).is_none());
    assert!(recent_audio_drops(both, before).is_none());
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
    if let Some(advice) = crate::voice_connection::Status::from_stats(stats).advice() {
        lines.insert(0, advice.to_owned());
    }
    lines.push("Relay RTT excludes microphone capture, encoding and playback delay.".to_owned());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(feature = "native-rtc")]
    fn screen_stats_do_not_leak_window_titles_or_report_targets_as_measurements() {
        let mut stats = crate::capture::CaptureDiagnostics {
            source: "Private document".into(),
            video_codec: "NVENC".into(),
            target_fps: 60,
            ..Default::default()
        };
        let text = screen_lines(&stats).join(" ");
        assert!(!text.contains("Private") && !text.contains("60") && !text.contains("Sent:"));
        stats.hardware_latency_ms = Some(5.2);
        stats.outbound_mbps = Some(7.81);
        let text = screen_lines(&stats).join(" ");
        assert!(text.contains("NVENC") && text.contains("5.2 ms") && text.contains("7.81 Mbit/s"));
    }

    #[test]
    fn advice_clears_after_recovery_and_ignores_stale_latency() {
        let mut stats = NetworkStats {
            udp_reachable: true,
            udp_round_trip_ms: Some(200.0),
            udp_round_trip_age: Some(std::time::Duration::from_secs(1)),
            ..NetworkStats::default()
        };
        assert!(lines(&stats)[0].contains("high latency"));
        stats.udp_round_trip_age = Some(std::time::Duration::from_secs(10));
        assert!(!lines(&stats).iter().any(|line| line.contains("high latency")));
        stats.udp_reachable = false;
        stats.tcp_active = true;
        assert!(lines(&stats)[0].contains("backup connection"));
        stats.tcp_active = false;
        stats.udp_reachable = true;
        assert!(!lines(&stats).iter().any(|line| line.contains("backup connection")));
    }

    #[test]
    fn lines_follow_the_classic_page() {
        let stats = NetworkStats { sent_packets: 5, udp_reachable: true, ..NetworkStats::default() };
        let lines = lines(&stats);
        assert!(lines[0].starts_with("Packets sent: 5"));
        assert!(lines.iter().any(|l| l == "UDP reachable"));
        assert!(lines.iter().any(|l| l.starts_with("Speakers: compatibility audio driver")));
    }
}
