//! Relative transit delay and a recent 95th percentile, inspired by NetEq's
//! PacketArrivalHistory and UnderrunOptimizer. Relay-specific Rust policy;
//! no transport counters, audio stretching or extra playout queue.
use relay_protocol::AUDIO_SAMPLE_RATE;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(5);
// Someone who speaks in short sentences sends less in that time. The last five
// seconds of speech count then, up to this age: a share of a few packets says
// little about the next ones.
const LONGEST_WINDOW: Duration = Duration::from_secs(20);
const ENOUGH_SAMPLES: usize = 500;
// Two seconds of the shortest supported 2.5 ms packets, never unbounded.
const MAX_SAMPLES: usize = 800;
const MAX_GAP: Duration = Duration::from_millis(200);

pub(crate) enum Observation {
    Reset,
    Ignore,
    DelayMs(u32),
}

struct Arrival {
    at: Instant,
    source: u64,
    transit_us: i128,
    relative_us: u32,
}

pub(crate) struct RelativeDelay {
    anchor: Option<(u64, Instant)>,
    newest: Option<(u64, Instant)>,
    last_arrival: Option<Instant>,
    history: VecDeque<Arrival>,
    sorted: Vec<u32>,
}

impl Default for RelativeDelay {
    fn default() -> Self {
        Self {
            anchor: None,
            newest: None,
            last_arrival: None,
            history: VecDeque::with_capacity(MAX_SAMPLES),
            sorted: Vec::with_capacity(MAX_SAMPLES),
        }
    }
}

impl RelativeDelay {
    fn reset(&mut self, source: u64, now: Instant) -> Observation {
        self.anchor = Some((source, now));
        self.newest = Some((source, now));
        self.last_arrival = Some(now);
        self.history.clear();
        self.history.push_back(Arrival {
            at: now,
            source,
            transit_us: 0,
            relative_us: 0,
        });
        Observation::Reset
    }

    /// How much longer this packet was on its way than the first one.
    fn transit_us(&self, source: u64, now: Instant) -> i128 {
        let (anchor, start) = self.anchor.unwrap_or((source, now));
        now.saturating_duration_since(start).as_micros() as i128
            - (i128::from(source) - i128::from(anchor)) * 1_000_000 / i128::from(AUDIO_SAMPLE_RATE)
    }

    /// The first packet after a pause fits the packets before it.
    fn same_clock(&self, source: u64, now: Instant) -> bool {
        let transit = self.transit_us(source, now);
        self.history.back().is_some_and(|last| {
            now.saturating_duration_since(last.at) <= LONGEST_WINDOW
                && (transit - last.transit_us).unsigned_abs() <= MAX_GAP.as_micros()
        })
    }

    pub(crate) fn observe(&mut self, source: u64, restart: bool, now: Instant) -> Observation {
        let Some((newest, received)) = self.newest else {
            return self.reset(source, now);
        };
        let gap = source.abs_diff(newest) as u128 * 1_000_000 / u128::from(AUDIO_SAMPLE_RATE);
        let paused = restart
            || (source > newest
                && (gap > MAX_GAP.as_micros() || now.saturating_duration_since(received) > MAX_GAP));
        // The sender's clock runs on between sentences, so what was measured
        // before the pause still holds, unless the clock stood still (muted).
        if self.last_arrival.is_some_and(|last| now < last)
            || (paused && (source <= newest || !self.same_clock(source, now)))
        {
            return self.reset(source, now);
        }
        // An obsolete/replayed clock cannot replace the newest timing baseline.
        if (source < newest && gap > MAX_GAP.as_micros())
            || self.history.iter().any(|sample| sample.source == source)
        {
            return Observation::Ignore;
        }
        self.last_arrival = Some(now);
        if source > newest {
            self.newest = Some((source, now));
        }
        while self.history.front().is_some_and(|sample| {
            let age = now.saturating_duration_since(sample.at);
            age > LONGEST_WINDOW || (age > WINDOW && self.history.len() >= ENOUGH_SAMPLES)
        }) || self.history.len() >= MAX_SAMPLES
        {
            self.history.pop_front();
        }
        let transit_us = self.transit_us(source, now);
        let minimum = self
            .history
            .iter()
            .map(|sample| sample.transit_us)
            .min()
            .unwrap_or(transit_us)
            .min(transit_us);
        let relative_us = (transit_us - minimum).clamp(0, 200_000) as u32;
        // Keep each delay as measured at arrival. Recomputing old delays against
        // a newly faster route would invent congestion after an improvement.
        self.history.push_back(Arrival {
            at: now,
            source,
            transit_us,
            relative_us,
        });
        self.sorted.clear();
        self.sorted
            .extend(self.history.iter().map(|sample| sample.relative_us));
        self.sorted.sort_unstable();
        let index = (self.sorted.len() * 95).div_ceil(100).saturating_sub(1);
        Observation::DelayMs(self.sorted[index].div_ceil(1000))
    }

    /// The share of the recent packets, in thousandths, which a buffer of
    /// `delay_ms` would have had too late.
    pub(crate) fn late_share(&self, delay_ms: u32) -> u32 {
        let in_time = self.sorted.partition_point(|&delay| delay <= delay_ms * 1000);
        ((self.sorted.len() - in_time) * 1000 / self.sorted.len().max(1)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_delay_handles_reordering_without_poisoning_the_next_packet() {
        let start = Instant::now();
        let mut tracker = RelativeDelay::default();
        let mut measured = 0;
        let mut arrivals: Vec<_> = (0..400u64)
            .map(|n| (n * 10 + if n % 4 == 0 { 25 } else { 0 }, n))
            .collect();
        arrivals.sort_unstable();
        for (ms, n) in arrivals {
            if let Observation::DelayMs(delay) =
                tracker.observe(n * 480, false, start + Duration::from_millis(ms))
            {
                measured = delay;
            }
        }
        assert_eq!(measured, 25);
    }
    #[test]
    fn faster_route_and_clock_drift_do_not_invent_extra_buffering() {
        let start = Instant::now();
        let mut tracker = RelativeDelay::default();
        for n in 0..1200u64 {
            let path_us = if n < 600 { 40_000 } else { 0 };
            // 100 ppm drift. Skip the overlapping transition packets to isolate
            // the faster baseline; the separate reorder trace covers overlaps.
            let now = start + Duration::from_micros(n * 10_000 + path_us + n);
            if (600..604).contains(&n) {
                continue;
            }
            if let Observation::DelayMs(delay) = tracker.observe(n * 480, n == 0, now) {
                assert!(delay <= 1, "{n}: {delay}");
            }
        }
    }
    #[test]
    fn history_is_bounded_and_duplicates_and_old_packets_do_not_change_it() {
        let start = Instant::now();
        let mut tracker = RelativeDelay::default();
        for n in 0..4000u64 {
            tracker.observe(n * 120, false, start + Duration::from_micros(n * 2500));
        }
        assert!(tracker.history.len() <= MAX_SAMPLES);
        let len = tracker.history.len();
        assert!(matches!(
            tracker.observe(3999 * 120, false, start + Duration::from_secs(10)),
            Observation::Ignore
        ));
        assert!(matches!(
            tracker.observe(1, false, start + Duration::from_secs(10)),
            Observation::Ignore
        ));
        assert_eq!(tracker.history.len(), len);
        assert!(matches!(
            tracker.observe(0, true, start + Duration::from_secs(20)),
            Observation::Reset
        ));
        assert_eq!(tracker.history.len(), 1);
    }
}
