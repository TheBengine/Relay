//! Receive timing policy only; never operates on transport or encryption counters.
use crate::arrival_delay::{Observation, RelativeDelay};
use std::time::{Duration, Instant};

pub(crate) const MIN_DELAY_MS: u32 = 5;
pub(crate) const INITIAL_DELAY_MS: u32 = 20;
pub(crate) const MAX_DELAY_MS: u32 = 80;
const RAISE_INTERVAL: Duration = Duration::from_secs(1);
/// Large measured transit spikes (95th percentile >= 30 ms above current target)
/// step up faster so sudden burst delays settle without seconds of underruns,
/// while mild jitter keeps the existing gradual 10 ms/s ramp.
const OBSERVE_RAISE_INTERVAL: Duration = Duration::from_millis(300);
const LARGE_SPIKE_DELTA_MS: u32 = 30;
const MAX_OBSERVE_STEP_MS: u32 = 30;
/// This much speech without trouble lowers the buffer. Pauses do not count.
const RECOVERY_INTERVAL: Duration = Duration::from_secs(1);
/// The same for going below the startup target.
const TIGHT_INTERVAL: Duration = Duration::from_secs(5);
/// Everything said is delayed by the buffer, also the packets that were on
/// time. So it grows only while each 5 ms more saves one packet in a hundred.
/// Replayed from a call over iroh's relay: 1.3 % late with 57 ms, where the
/// slowest of 20 packets asked for 75 ms and still had 0.7 % late.
const MS_PER_LATE_PERCENT: u32 = 5;
/// The mixer takes a packet up to one step before its exact time.
const MIXER_ROOM_MS: u32 = 5;
/// Nothing for this long is a pause.
const PAUSE: Duration = Duration::from_millis(200);
/// Below the startup target one packet that is late by more than 5 ms is heard
/// as a gap. A connection where that happens keeps the startup target for this
/// long, and twice as long after each further time.
const TIGHT_RETRY: Duration = Duration::from_secs(10);
const MAX_TIGHT_RETRY: Duration = Duration::from_secs(16 * 60);

pub(crate) struct AdaptiveDelay {
    target_ms: u32,
    arrivals: RelativeDelay,
    last_raise: Option<Instant>,
    last_observe_raise: Option<Instant>,
    good_since: Option<Instant>,
    last_observed: Option<Instant>,
    tight_retry: Duration,
    tight_after: Option<Instant>,
}

impl Default for AdaptiveDelay {
    fn default() -> Self {
        Self {
            target_ms: INITIAL_DELAY_MS,
            arrivals: RelativeDelay::default(),
            last_raise: None,
            last_observe_raise: None,
            good_since: None,
            last_observed: None,
            tight_retry: TIGHT_RETRY,
            tight_after: None,
        }
    }
}

impl AdaptiveDelay {
    pub(crate) fn target_ms(&self) -> u32 {
        self.target_ms
    }

    pub(crate) fn observe(&mut self, timestamp: u64, restart: bool, now: Instant) {
        let silent = self.last_observed.replace(now).map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        if silent > PAUSE {
            self.good_since = self.good_since.map(|since| since + silent);
        }
        let suggested = match self.arrivals.observe(timestamp, restart, now) {
            Observation::Reset => {
                self.good_since = None;
                return;
            }
            Observation::Ignore => return,
            // A stable 95th percentile leaves room for one 2.5 ms mixer tick
            // inside a 5 ms buffer. Preserve the previous headroom on jittery links.
            Observation::DelayMs(0..=2) if self.tight_after.is_none_or(|at| now >= at) => {
                MIN_DELAY_MS
            }
            Observation::DelayMs(_) => self.worthwhile_ms(),
        };
        if suggested > self.target_ms {
            self.good_since = None;
            self.leave_tight(now);
            if suggested >= self.target_ms + LARGE_SPIKE_DELTA_MS {
                if self
                    .last_observe_raise
                    .is_none_or(|at| now.saturating_duration_since(at) >= OBSERVE_RAISE_INTERVAL)
                {
                    self.target_ms = suggested
                        .min(self.target_ms + MAX_OBSERVE_STEP_MS)
                        .min(MAX_DELAY_MS);
                    self.last_observe_raise = Some(now);
                    self.last_raise = Some(now);
                }
            } else {
                self.raise(now);
            }
        } else if suggested < self.target_ms {
            let since = *self.good_since.get_or_insert(now);
            let interval = if self.target_ms <= INITIAL_DELAY_MS { TIGHT_INTERVAL } else { RECOVERY_INTERVAL };
            if now.saturating_duration_since(since) >= interval {
                self.target_ms = if self.target_ms <= INITIAL_DELAY_MS {
                    suggested
                } else {
                    self.target_ms.saturating_sub(10).max(suggested)
                };
                self.good_since = Some(now);
            }
        } else {
            self.good_since = None;
        }
    }

    /// The delay where waiting longer costs more than the late packets do.
    fn worthwhile_ms(&self) -> u32 {
        (INITIAL_DELAY_MS..=MAX_DELAY_MS)
            .step_by(10)
            .min_by_key(|&delay| {
                delay * 10 + self.arrivals.late_share(delay - MIXER_ROOM_MS) * MS_PER_LATE_PERCENT
            })
            .unwrap_or(INITIAL_DELAY_MS)
    }

    pub(crate) fn late_packet(&mut self, now: Instant) {
        // An actual late arrival proves that the current deadline was too
        // short. A missing packet alone cannot prove that waiting would help.
        self.good_since = None;
        self.leave_tight(now);
        self.raise(now);
    }

    fn leave_tight(&mut self, now: Instant) {
        if self.target_ms < INITIAL_DELAY_MS {
            self.tight_after = Some(now + self.tight_retry);
            self.tight_retry = (self.tight_retry * 2).min(MAX_TIGHT_RETRY);
        }
    }

    fn raise(&mut self, now: Instant) {
        if self
            .last_raise
            .is_none_or(|at| now.saturating_duration_since(at) >= RAISE_INTERVAL)
        {
            self.target_ms = (self.target_ms + 10).clamp(INITIAL_DELAY_MS, MAX_DELAY_MS);
            self.last_raise = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_minute_and_short_jitter_recover_within_twenty_seconds() {
        let now = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for n in 0..6000u64 {
            policy.observe(n * 480, n == 0, now + Duration::from_millis(n * 10));
        }
        assert_eq!(policy.target_ms(), 5);
        policy.late_packet(now + Duration::from_secs(60));
        policy.late_packet(now + Duration::from_secs(61));
        assert_eq!(policy.target_ms(), 30);
        for n in 6000..8000u64 {
            policy.observe(
                n * 480,
                n == 6000,
                now + Duration::from_millis(n * 10 + 2000),
            );
        }
        assert_eq!(policy.target_ms(), 5);
    }

    #[test]
    fn stable_arrival_and_clock_gaps_do_not_invent_congestion() {
        let now = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for n in 0..1000u64 {
            policy.observe(n * 960, n == 0, now + Duration::from_millis(n * 20));
        }
        assert_eq!(policy.target_ms(), 5);
        policy.observe(960_000 + 48_000, true, now + Duration::from_secs(21));
        policy.observe(u64::MAX, false, now + Duration::from_secs(22));
        assert_eq!(policy.target_ms(), 5);
    }

    #[test]
    fn uneven_arrival_and_reorder_raise_slowly_then_recover_with_live_samples() {
        let now = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for n in 0..300u64 {
            // Ordered arrival, unequal transit delays; every pair remains 40 ms.
            let arrival = n * 20 + if n % 2 == 0 { 0 } else { 19 };
            policy.observe(n * 960, n == 0, now + Duration::from_millis(arrival));
        }
        // 19 ms relative transit variation fits a 30 ms target with jitter headroom.
        assert_eq!(policy.target_ms(), 30);
        let raised = policy.target_ms();
        // No traffic is not recovery evidence.
        policy.observe(300 * 960, true, now + Duration::from_secs(60));
        assert_eq!(policy.target_ms(), raised);
        for n in 1..=2000u64 {
            policy.observe(
                (300 + n) * 960,
                false,
                now + Duration::from_secs(60) + Duration::from_millis(n * 20),
            );
        }
        assert_eq!(policy.target_ms(), 5);
        // Arrival order with a backwards source timestamp must remain bounded.
        policy.observe(3000 * 960, false, now + Duration::from_secs(101));
        policy.observe(
            2999 * 960,
            false,
            now + Duration::from_secs(101) + Duration::from_millis(1),
        );
        assert!((5..=80).contains(&policy.target_ms()));
    }

    #[test]
    fn repeated_late_packets_have_a_hard_ceiling_and_raise_cooldown() {
        let now = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for n in 0..1000 {
            policy.late_packet(now + Duration::from_millis(n));
        }
        assert_eq!(policy.target_ms(), 30);
        for n in 1000..10_000 {
            policy.late_packet(now + Duration::from_millis(n));
        }
        assert_eq!(policy.target_ms(), 80);
    }

    #[test]
    fn large_burst_delay_spike_adapts_quickly_then_recovers_to_five_ms() {
        let now = Instant::now();
        let mut policy = AdaptiveDelay::default();
        // Steady 10 ms stream for 500 ms.
        for n in 0..50u64 {
            policy.observe(n * 480, n == 0, now + Duration::from_millis(n * 10));
        }
        assert_eq!(policy.target_ms(), 20);
        // Sudden 55 ms burst delay spike arrives across several packets.
        for n in 50..60u64 {
            policy.observe(n * 480, false, now + Duration::from_millis(n * 10 + 55));
        }
        assert!(
            policy.target_ms() >= 50,
            "large burst spike must lift quickly instead of 10 ms/s: got {} ms",
            policy.target_ms()
        );
        // Steady arrival afterwards returns cleanly to the 5 ms floor.
        for n in 60..3500u64 {
            policy.observe(n * 480, false, now + Duration::from_millis(n * 10 + 55));
        }
        assert_eq!(policy.target_ms(), 5);
    }

    /// Ordinary Wi-Fi: steady, but every few seconds the radio looks for other
    /// networks and one packet comes 15 ms late.
    #[test]
    fn a_connection_with_rare_hiccups_stops_going_back_to_five_ms() {
        let origin = Instant::now();
        let mut policy = AdaptiveDelay::default();
        let (mut audible, mut last) = (0, 0);
        for packet in 0..30_000u64 {
            let hiccup = packet % 700 == 699;
            let late_by = if hiccup { 15 } else { 0 };
            let now = origin + Duration::from_millis(packet * 10 + late_by);
            policy.observe(packet * 480, packet == 0, now);
            if late_by > u64::from(policy.target_ms()) {
                policy.late_packet(now);
                audible += 1;
                last = packet / 100;
            }
        }
        assert!(audible <= 6, "{audible} audible gaps in five minutes, the last after {last} s");
    }

    /// Between sentences nothing is sent, and the next one starts anew.
    #[test]
    fn ordinary_pauses_do_not_keep_the_buffer_at_its_ceiling() {
        let origin = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for second in 0..10 {
            policy.late_packet(origin + Duration::from_secs(second));
        }
        assert_eq!(policy.target_ms(), MAX_DELAY_MS);
        // 0.6 s of speech, 0.4 s of silence, arriving within 4 ms of each other.
        for sentence in 0..60u64 {
            for packet in 0..60u64 {
                let sent = 10_000 + sentence * 1000 + packet * 10;
                let now = origin + Duration::from_millis(sent + packet % 5);
                policy.observe(sent * 48, packet == 0, now);
            }
        }
        assert_eq!(policy.target_ms(), INITIAL_DELAY_MS);
    }

    #[test]
    fn a_steady_connection_still_reaches_five_ms_after_one_hiccup() {
        let origin = Instant::now();
        let mut policy = AdaptiveDelay::default();
        for packet in 0..6_000u64 {
            let now = origin + Duration::from_millis(packet * 10);
            policy.observe(packet * 480, packet == 0, now);
            if packet == 1_000 {
                assert_eq!(policy.target_ms(), MIN_DELAY_MS);
                policy.late_packet(now);
            }
            if packet == 2_000 {
                assert_eq!(policy.target_ms(), INITIAL_DELAY_MS);
            }
        }
        assert_eq!(policy.target_ms(), MIN_DELAY_MS);
    }
}
