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
const RECOVERY_INTERVAL: Duration = Duration::from_secs(5);

pub(crate) struct AdaptiveDelay {
    target_ms: u32,
    arrivals: RelativeDelay,
    last_raise: Option<Instant>,
    last_observe_raise: Option<Instant>,
    good_since: Option<Instant>,
}

impl Default for AdaptiveDelay {
    fn default() -> Self {
        Self {
            target_ms: INITIAL_DELAY_MS,
            arrivals: RelativeDelay::default(),
            last_raise: None,
            last_observe_raise: None,
            good_since: None,
        }
    }
}

impl AdaptiveDelay {
    pub(crate) fn target_ms(&self) -> u32 {
        self.target_ms
    }

    pub(crate) fn observe(&mut self, timestamp: u64, restart: bool, now: Instant) {
        let suggested = match self.arrivals.observe(timestamp, restart, now) {
            Observation::Reset => {
                self.good_since = None;
                return;
            }
            Observation::Ignore => return,
            // A stable 95th percentile leaves room for one 2.5 ms mixer tick
            // inside a 5 ms buffer. Preserve the previous headroom on jittery links.
            Observation::DelayMs(0..=2) => MIN_DELAY_MS,
            Observation::DelayMs(delay) => delay.saturating_add(10).div_ceil(10)
                .saturating_mul(10).clamp(INITIAL_DELAY_MS, MAX_DELAY_MS),
        };
        if suggested > self.target_ms {
            self.good_since = None;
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
            if now.saturating_duration_since(since) >= RECOVERY_INTERVAL {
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

    pub(crate) fn late_packet(&mut self, now: Instant) {
        // An actual late arrival proves that the current deadline was too
        // short. A missing packet alone cannot prove that waiting would help.
        self.good_since = None;
        self.raise(now);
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
}
