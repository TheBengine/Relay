//! Prioritize speech on sustained receive trouble or measured uplink pressure.
//! File uploads also yield while the microphone sends, even in audio-only calls.
use crate::voice_quality::Quality;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Incoming trouble must persist this long to activate protection. The
/// quality figures already cover 5-10 s, so a single dropout stays below the
/// thresholds below rather than being filtered here.
const ENTER_AFTER: Duration = Duration::from_secs(3);
/// Video pressure counts this long after it was seen. Samples come every 2 s.
const LIMITED_FOR: Duration = Duration::from_secs(5);
/// Throttling ends after voice has been healthy this long.
const EXIT_AFTER: Duration = Duration::from_secs(10);

static PRESSURE: AtomicBool = AtomicBool::new(false);
static TRANSMITTING: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_transmitting(active: bool) {
    TRANSMITTING.store(active, Ordering::Release);
}

pub(crate) fn pace_upload() -> bool {
    upload_should_yield(pressured(), TRANSMITTING.load(Ordering::Acquire))
}

fn upload_should_yield(pressure: bool, transmitting: bool) -> bool {
    pressure || transmitting
}

// A bandwidth-limited WebRTC sender can precede audible packet loss. Keep
// only the newest observation across camera and screen, never a queue.
static LIMITED_AT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

#[cfg(feature = "native-rtc")]
pub(crate) fn report_bandwidth_limit(at: Instant) {
    if let Ok(mut last) = LIMITED_AT.lock() {
        *last = Some(last.map_or(at, |old| old.max(at)));
    }
}

/// Bits per second a viewer of our call gets, while pictures wait for them.
/// Only the newest one counts.
static VIEWER_BEHIND: std::sync::Mutex<Option<(Instant, u64)>> = std::sync::Mutex::new(None);

pub(crate) fn report_viewer_behind(kbit: u32) {
    if let Ok(mut last) = VIEWER_BEHIND.lock() {
        *last = Some((Instant::now(), u64::from(kbit) * 1000));
    }
}

#[cfg(feature = "native-rtc")]
pub(crate) fn viewer_behind() -> Option<(Instant, u64)> {
    VIEWER_BEHIND.lock().ok().and_then(|last| *last)
}

/// Read by the video, upload and replica workers.
pub(crate) fn pressured() -> bool {
    PRESSURE.load(Ordering::Acquire)
}

/// Only the voice worker publishes; it clears the flag when the call ends.
pub(crate) fn publish(active: bool) {
    PRESSURE.store(active, Ordering::Release);
}

pub(crate) fn struggling(quality: &Quality) -> bool {
    quality.late_percent >= 3.0 || quality.loss_percent >= 3.0 || quality.jitter_ms >= 30.0
}

/// Below `struggling`, but not clean either. While our own video fills the
/// uplink this is enough to act at once instead of after `ENTER_AFTER`.
fn strained(quality: &Quality) -> bool {
    quality.late_percent >= 1.0 || quality.loss_percent >= 1.0 || quality.jitter_ms >= 20.0
}

/// Keep the diagnostics for incoming voice separate. A listener can hear
/// gaps in our speech even when we hear them perfectly.
pub(crate) fn bidirectional_quality(
    incoming: Option<Quality>,
    reports: impl Iterator<Item = crate::voice_quality::Bursts>,
) -> Option<Quality> {
    let outbound = crate::voice_quality::loss_evidence(reports.map(|report| report.quality()));
    crate::voice_quality::worst(incoming.into_iter().chain(outbound))
}

/// Clears the flag when the voice worker ends, also by panic.
pub(crate) struct ClearOnExit;

impl Drop for ClearOnExit {
    fn drop(&mut self) {
        set_transmitting(false);
        publish(false);
    }
}

#[derive(Default)]
pub(crate) struct Detector {
    bad_since: Option<Instant>,
    healthy_since: Option<Instant>,
    limited_at: Option<Instant>,
    active: bool,
}

impl Detector {
    /// Only the live voice worker consumes RTC pressure. Ignore samples from
    /// previous calls and late stats tasks.
    pub(crate) fn observe_live(&mut self, quality: Option<Quality>, now: Instant, joined: Instant) -> bool {
        let limited = LIMITED_AT.lock().ok().and_then(|mut last| last.take());
        self.observe_link(quality, now, joined, limited)
    }

    fn observe_link(&mut self, quality: Option<Quality>, now: Instant, joined: Instant, limited: Option<Instant>) -> bool {
        if let Some(at) = limited.filter(|at| *at >= joined) {
            self.limited_at = Some(self.limited_at.map_or(at, |old| old.max(at)));
        }
        // WebRTC keeps video inside the uplink by itself, and calls it limited
        // whenever the picture could use more: at the start of every share, and
        // all the time for a detailed 1080p or 4K screen. Lowering the share for
        // that alone made it blurry in calls where everyone was heard well.
        let limited = self
            .limited_at
            .is_some_and(|at| now.saturating_duration_since(at) <= LIMITED_FOR);
        if limited && quality.as_ref().is_some_and(strained) {
            self.bad_since.get_or_insert(now);
            self.healthy_since = None;
            self.active = true;
            return true;
        }
        self.observe(quality, now)
    }

    /// Feed the current incoming quality (None: not enough packets, which counts
    /// as healthy so silence never keeps throttling on). Returns the state.
    pub(crate) fn observe(&mut self, quality: Option<Quality>, now: Instant) -> bool {
        if quality.as_ref().is_some_and(struggling) {
            self.healthy_since = None;
            let since = *self.bad_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= ENTER_AFTER {
                self.active = true;
            }
        } else {
            self.bad_since = None;
            let since = *self.healthy_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= EXIT_AFTER {
                self.active = false;
            }
        }
        self.active
    }
}

// Avoid a one-megabyte burst at the beginning of each second. Under
// pressure, each upload can send 4 KiB per 32 ms (125 KiB/s).
pub(crate) const UPLOAD_CHUNK: u64 = 4096;
pub(crate) const UPLOAD_WINDOW: Duration = Duration::from_millis(32);
/// The end of a request nobody waits for any more. What ends an upload for the
/// person is time without progress (`network_slow_line`).
pub(crate) const UPLOAD_TIMEOUT: Duration = Duration::from_secs(4 * 3600);

pub(crate) fn upload_wait(pressured: bool, sent: u64, elapsed: Duration) -> Option<Duration> {
    (pressured && sent >= UPLOAD_CHUNK && elapsed < UPLOAD_WINDOW)
        .then(|| UPLOAD_WINDOW - elapsed)
}

/// How long a scheduled replica pull may wait for voice before it runs anyway.
pub(crate) const REPLICA_MAX_DEFER: Duration = Duration::from_secs(60);

/// The first pull and "Check now" are never held back.
pub(crate) fn defer_replica(pressured: bool, waited: Duration, first: bool, requested: bool) -> bool {
    pressured && !first && !requested && waited < REPLICA_MAX_DEFER
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quality(loss: f32, late: f32, jitter: f32) -> Option<Quality> {
        Some(Quality { loss_percent: loss, late_percent: late, jitter_ms: jitter, expected: 100 })
    }

    #[test]
    fn short_blips_do_not_throttle_and_sustained_trouble_does() {
        let start = Instant::now();
        let mut detector = Detector::default();
        // One 200 ms dropout at 10 ms packets is 2 % over the 10 s window.
        assert!(!detector.observe(quality(2.0, 0.0, 0.0), start));
        assert!(!detector.observe(quality(2.0, 0.0, 0.0), start + Duration::from_secs(8)));
        assert!(!detector.observe(quality(5.0, 0.0, 0.0), start + Duration::from_secs(9)));
        assert!(!detector.observe(quality(0.0, 0.0, 0.0), start + Duration::from_millis(9500)));
        assert!(!detector.observe(quality(0.0, 4.0, 0.0), start + Duration::from_secs(10)));
        assert!(!detector.observe(quality(0.0, 4.0, 0.0), start + Duration::from_secs(12)));
        assert!(detector.observe(quality(0.0, 4.0, 0.0), start + Duration::from_millis(13100)));
    }

    #[test]
    fn release_waits_for_ten_healthy_seconds() {
        let start = Instant::now();
        let mut detector = Detector::default();
        detector.observe(quality(0.0, 0.0, 45.0), start);
        assert!(!detector.observe(quality(0.0, 0.0, 45.0), start + Duration::from_secs(2)));
        assert!(detector.observe(quality(0.0, 0.0, 45.0), start + Duration::from_secs(3)));
        assert!(detector.observe(quality(0.1, 0.0, 5.0), start + Duration::from_secs(3)));
        assert!(detector.observe(None, start + Duration::from_secs(12)), "still within ten seconds");
        // Trouble again restarts the healthy clock.
        assert!(detector.observe(quality(4.5, 0.0, 0.0), start + Duration::from_secs(12)));
        assert!(detector.observe(quality(0.0, 0.0, 0.0), start + Duration::from_secs(13)));
        assert!(detector.observe(quality(0.0, 0.0, 0.0), start + Duration::from_secs(20)));
        assert!(!detector.observe(quality(0.0, 0.0, 0.0), start + Duration::from_secs(23)));
    }

    #[test]
    fn a_share_that_could_use_more_bandwidth_keeps_its_quality_while_voice_is_clean() {
        let start = Instant::now();
        let mut detector = Detector::default();
        for second in 0..120 {
            let now = start + Duration::from_secs(second);
            assert!(!detector.observe_link(quality(0.4, 0.0, 6.0), now, start, Some(now)));
            assert!(!detector.observe_link(None, now, start, Some(now)), "nobody speaks");
        }
    }

    #[test]
    fn video_pressure_protects_strained_voice_at_once_and_expires() {
        let start = Instant::now();
        let now = start + Duration::from_secs(6);
        let mut detector = Detector::default();
        let strained = quality(1.2, 0.0, 0.0);
        assert!(!detector.observe_link(strained, now, now, Some(now - Duration::from_secs(1))), "an earlier call");
        assert!(!detector.observe_link(strained, now, start, Some(start)), "an old sample");
        assert!(detector.observe_link(strained, now, start, Some(now)));
        let at = |seconds| now + Duration::from_secs(seconds);
        assert!(detector.observe_link(strained, at(4), start, None));
        assert!(detector.observe_link(quality(0.0, 0.0, 2.0), at(5), start, Some(at(5))));
        assert!(detector.observe_link(quality(0.0, 0.0, 2.0), at(14), start, Some(at(14))));
        assert!(!detector.observe_link(quality(0.0, 0.0, 2.0), at(15), start, Some(at(15))), "voice is clean again");
    }

    #[test]
    fn one_sided_loss_protects_voice_only_with_enough_reported_packets() {
        let start = Instant::now();
        let report = |expected| crate::voice_quality::Bursts {
            expected, loss_percent: 5.0, burst_lost: 0, loss_events: 5,
        };
        let clean = quality(0.0, 0.0, 1.0);
        let mut detector = Detector::default();
        assert!(!detector.observe(bidirectional_quality(clean, [report(20)].into_iter()), start));
        let bad = bidirectional_quality(clean, [report(100)].into_iter());
        assert!(!detector.observe(bad, start + Duration::from_secs(3)));
        assert!(detector.observe(bad, start + Duration::from_secs(6)));
        assert_eq!(clean.unwrap().loss_percent, 0.0);
    }

    #[test]
    fn audio_only_uploads_yield_to_local_speech_without_lowering_video() {
        assert!(upload_should_yield(false, true));
        assert!(upload_should_yield(true, false));
        assert!(upload_should_yield(true, true));
        assert!(!upload_should_yield(false, false));
    }

    #[test]
    fn throttles_are_bounded_and_released() {
        let window = Duration::from_millis(10);
        assert_eq!(upload_wait(false, UPLOAD_CHUNK, window), None);
        assert_eq!(upload_wait(true, UPLOAD_CHUNK - 1, window), None);
        assert_eq!(upload_wait(true, UPLOAD_CHUNK, window), Some(Duration::from_millis(22)));
        assert_eq!(upload_wait(true, UPLOAD_CHUNK, UPLOAD_WINDOW), None);
        let chunks = (relay_protocol::MAX_SUPPORTED_UPLOAD_BYTES as u64).div_ceil(UPLOAD_CHUNK);
        assert!(UPLOAD_WINDOW * (chunks as u32) + Duration::from_secs(60) < UPLOAD_TIMEOUT);
        assert!(defer_replica(true, Duration::from_secs(10), false, false));
        assert!(!defer_replica(true, REPLICA_MAX_DEFER, false, false), "a copy is never postponed long");
        assert!(!defer_replica(true, Duration::ZERO, true, false), "the first copy is not held");
        assert!(!defer_replica(true, Duration::ZERO, false, true), "Check now is not held");
        assert!(!defer_replica(false, Duration::ZERO, false, false));
    }
}
