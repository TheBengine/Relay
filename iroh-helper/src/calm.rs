//! Keeps a call's delay low when the way to a friend is slow.
//!
//! The usual sender (Cubic) speeds up until packets are lost. iroh's relays lose
//! nothing: a relay which has had enough reads the connection more slowly, and
//! everything sent too early waits in a queue on the way. Voice then waits
//! behind the pictures, for seconds. So the round trip is watched as well: when
//! it grows well past what this path needs, no more is kept on the way than the
//! other end was seen to take in that time.
use iroh::endpoint::{Controller, ControllerFactory, ControllerMetrics, RttEstimator};
use noq_proto::congestion::CubicConfig;
use std::{
    any::Any,
    sync::Arc,
    time::{Duration, Instant},
};

/// Waiting this much longer than the path needs is a queue, not jitter.
const QUEUE: Duration = Duration::from_millis(40);
/// Voice alone needs about this much, whatever the round trip is.
const FLOOR_BYTES_PER_SECOND: f64 = 12_000.0;
/// Round trips on the smallest window without the queue going away: then it is
/// not ours. The path became longer, or somebody else fills it.
const NOT_OURS: u32 = 3;

/// More is tried this often while part of it has to wait.
const SLOWLY: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub(crate) struct Calm;

impl ControllerFactory for Calm {
    fn build(self: Arc<Self>, now: Instant, mtu: u16) -> Box<dyn Controller> {
        Box::new(CalmController {
            inner: Arc::new(CubicConfig::default()).build(now, mtu),
            queue: Queue::new(now, mtu),
        })
    }
}

/// What came back since `since`, until a packet sent after it is confirmed.
#[derive(Clone, Copy, Debug)]
struct Round {
    since: Instant,
    bytes: u64,
    /// Of those, what came `QUEUE` later than an empty path takes, and half that.
    late: u64,
    slow: u64,
    fastest: Duration,
    /// Something had to wait for the window in this round.
    full: bool,
}

impl Round {
    fn new(since: Instant) -> Self {
        Self { since, bytes: 0, late: 0, slow: 0, fastest: Duration::MAX, full: false }
    }
}

/// The usual sender, held back while there is a queue.
#[derive(Debug)]
struct CalmController {
    inner: Box<dyn Controller>,
    queue: Queue,
}

/// Watches the round trip and says how much may be on the way.
#[derive(Clone, Copy, Debug)]
struct Queue {
    mtu: u64,
    /// The window while a queue has to be kept short.
    cap: Option<u64>,
    /// The round trip of an empty path.
    base: Option<Duration>,
    round: Round,
    /// Since when every packet came late.
    late: Option<Instant>,
    stuck: u32,
    /// When `cap` was last set.
    changed: Instant,
}

impl Queue {
    fn new(now: Instant, mtu: u16) -> Self {
        Self { mtu: mtu.into(), cap: None, base: None, round: Round::new(now), late: None, stuck: 0, changed: now }
    }

    /// `usual` is the window the usual sender would take.
    fn window(&self, usual: u64) -> u64 {
        self.cap.map_or(usual, |cap| cap.min(usual))
    }

    fn acked(&mut self, now: Instant, sent: Instant, bytes: u64, app_limited: bool, usual: u64) {
        self.round.bytes += bytes;
        self.round.full |= !app_limited;
        let round_trip = now.saturating_duration_since(sent);
        self.round.fastest = self.round.fastest.min(round_trip);
        if self.base.is_none_or(|base| round_trip <= base + QUEUE) {
            self.late = None;
        } else {
            self.round.late += bytes;
        }
        if self.base.is_some_and(|base| round_trip > base + QUEUE / 2) {
            self.round.slow += bytes;
            self.late.get_or_insert(now);
        }
        // The usual sender doubles its window in a round, so a queue which
        // begins is not left to grow until the round is over.
        let begins = self.cap.is_none()
            && self.late.is_some_and(|late| now.saturating_duration_since(late) >= QUEUE);
        if begins {
            self.round.fastest = self.round.fastest.max(round_trip);
        }
        if begins || sent >= self.round.since {
            self.round_ended(now, usual);
        }
    }

    fn round_ended(&mut self, now: Instant, usual: u64) {
        let round = std::mem::replace(&mut self.round, Round::new(now));
        let base = self.base.map_or(round.fastest, |base| base.min(round.fastest));
        self.base = Some(base);
        let floor = (4 * self.mtu).max((FLOOR_BYTES_PER_SECOND * round.fastest.as_secs_f64()) as u64);
        // A picture goes out in one piece. Its first packets find the path empty
        // and the rest wait behind them, and so does what is said meanwhile.
        if round.fastest > base + QUEUE || round.late * 2 > round.bytes {
            let seconds = now.saturating_duration_since(round.since).as_secs_f64().max(0.001);
            let fits = round.bytes as f64 / seconds * (base + QUEUE / 2).as_secs_f64();
            let cap = self.window(usual).min(fits as u64).max(floor);
            self.cap = Some(cap);
            self.changed = now;
            self.stuck = if cap == floor { self.stuck + 1 } else { 0 };
            if self.stuck >= NOT_OURS {
                self.base = Some(round.fastest);
                self.stuck = 0;
            }
            return;
        }
        self.stuck = 0;
        // Room again: take more only while more is wanted. What half waits for
        // already shows how much fits, so then it goes slowly.
        let soon = round.slow * 2 <= round.bytes || now.saturating_duration_since(self.changed) >= SLOWLY;
        if let Some(cap) = self.cap.filter(|_| round.full && soon) {
            self.changed = now;
            let more = cap + (cap / 8).max(self.mtu);
            self.cap = (more < usual).then_some(more);
        }
    }
}

impl Controller for CalmController {
    fn on_sent(&mut self, now: Instant, bytes: u64, largest_pn: u64) {
        self.inner.on_sent(now, bytes, largest_pn);
    }
    fn on_packet_sent(&mut self, now: Instant, bytes: u16, pn: u64) {
        self.inner.on_packet_sent(now, bytes, pn);
    }
    fn on_cwnd_limited(&mut self) {
        self.queue.round.full = true;
        self.inner.on_cwnd_limited();
    }
    fn on_ack(&mut self, now: Instant, sent: Instant, bytes: u64, pn: u64, app_limited: bool, rtt: &RttEstimator) {
        // While capped the other window is not in use, so it must not grow.
        self.inner.on_ack(now, sent, bytes, pn, app_limited || self.queue.cap.is_some(), rtt);
        self.queue.acked(now, sent, bytes, app_limited, self.inner.window());
    }
    fn on_end_acks(&mut self, now: Instant, in_flight: u64, app_limited: bool, largest: Option<u64>) {
        self.inner.on_end_acks(now, in_flight, app_limited, largest);
    }
    fn on_congestion_event(&mut self, now: Instant, sent: Instant, persistent: bool, ecn: bool, lost_bytes: u64, largest_lost: u64) {
        self.inner.on_congestion_event(now, sent, persistent, ecn, lost_bytes, largest_lost);
    }
    fn on_packet_lost(&mut self, lost_bytes: u16, pn: u64, now: Instant) {
        self.inner.on_packet_lost(lost_bytes, pn, now);
    }
    fn on_spurious_congestion_event(&mut self) {
        self.inner.on_spurious_congestion_event();
    }
    fn on_mtu_update(&mut self, new_mtu: u16) {
        self.queue.mtu = new_mtu.into();
        self.inner.on_mtu_update(new_mtu);
    }
    fn on_ack_frequency_update(&mut self, threshold: u64, max_ack_delay: Duration) {
        self.inner.on_ack_frequency_update(threshold, max_ack_delay);
    }
    fn window(&self) -> u64 {
        self.queue.window(self.inner.window())
    }
    fn metrics(&self) -> ControllerMetrics {
        let mut metrics = self.inner.metrics();
        metrics.congestion_window = self.window();
        metrics
    }
    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(Self { inner: self.inner.clone_box(), queue: self.queue })
    }
    fn initial_window(&self) -> u64 {
        self.inner.initial_window()
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A path which takes `rate` bytes a second and keeps the rest waiting.
    struct Path {
        queue: Queue,
        /// The usual sender's window: it grows with all that arrives.
        usual: u64,
        now: Instant,
        free_at: Instant,
        on_the_way: VecDeque<(Instant, Instant)>,
        number: u64,
    }

    const PACKET: u64 = 1200;

    impl Path {
        fn new() -> Self {
            let now = Instant::now();
            Self {
                queue: Queue::new(now, PACKET as u16),
                usual: 10 * PACKET,
                now,
                free_at: now,
                on_the_way: VecDeque::new(),
                number: 0,
            }
        }
        /// Sends as much as allowed for a while. Returns the longest round trip.
        fn run(&mut self, seconds: u64, rate: f64, round_trip: Duration) -> Duration {
            let end = self.now + Duration::from_secs(seconds);
            let mut longest = Duration::ZERO;
            while self.now < end {
                while (self.on_the_way.len() as u64 + 1) * PACKET <= self.queue.window(self.usual) {
                    self.free_at = self.free_at.max(self.now) + Duration::from_secs_f64(PACKET as f64 / rate);
                    self.on_the_way.push_back((self.now, self.free_at + round_trip));
                    self.number += 1;
                }
                let (sent, back) = self.on_the_way.pop_front().unwrap();
                self.now = self.now.max(back);
                longest = longest.max(self.now - sent);
                if self.queue.cap.is_none() {
                    self.usual += PACKET;
                }
                self.queue.acked(self.now, sent, PACKET, false, self.usual);
            }
            longest
        }
    }

    const RTT: Duration = Duration::from_millis(40);

    /// A shared screen and a voice: every 100 ms a picture, whose sizes repeat,
    /// every 10 ms a voice packet, which goes before pictures. Returns how long
    /// the voice packets were on their way, sorted, and the bytes of pictures
    /// still waiting at the end.
    fn call(queue: &mut Queue, seconds: u64, rate: f64, sizes: &[u64]) -> (Vec<Duration>, u64) {
        let start = queue.round.since;
        let mut free_at = start;
        let mut on_the_way: VecDeque<(Instant, Instant, u64)> = VecDeque::new();
        let (mut pictures, mut voice, mut delays) = (0, VecDeque::new(), Vec::new());
        for ms in 0..seconds * 1000 {
            let now = start + Duration::from_millis(ms);
            while on_the_way.front().is_some_and(|(_, back, _)| *back <= now) {
                let (sent, _, bytes) = on_the_way.pop_front().unwrap();
                queue.acked(now, sent, bytes, pictures == 0, 14_000);
            }
            if ms % 100 == 0 {
                pictures += sizes[ms as usize / 100 % sizes.len()];
            }
            if ms % 10 == 0 {
                voice.push_back(now);
            }
            loop {
                let used: u64 = on_the_way.iter().map(|(_, _, bytes)| bytes).sum();
                let (bytes, said) = match voice.front() {
                    Some(said) => (300, Some(*said)),
                    None if pictures > 0 => (PACKET.min(pictures), None),
                    None => break,
                };
                if used + bytes > queue.window(14_000) {
                    break;
                }
                free_at = free_at.max(now) + Duration::from_secs_f64(bytes as f64 / rate);
                on_the_way.push_back((now, free_at + RTT, bytes));
                match said {
                    Some(said) => {
                        voice.pop_front();
                        delays.push(free_at + RTT / 2 - said);
                    }
                    None => pictures -= bytes,
                }
            }
        }
        delays.drain(..delays.len() / 4);
        delays.sort();
        (delays, pictures)
    }

    /// The call between two homes on 23 December: 14 kB were on the way at once,
    /// and voice waited 100 to 170 ms behind each picture.
    #[test]
    fn voice_does_not_wait_behind_a_whole_picture() {
        let mut queue = Queue::new(Instant::now(), PACKET as u16);
        // 260 kbit/s of pictures and 240 of voice at its peak leave little room.
        let (delays, waiting) = call(&mut queue, 20, 65_000.0, &[10_000, 1_000, 1_000, 1_000, 1_000]);
        let slowest = delays[delays.len() * 95 / 100];
        assert!(waiting < 15_000, "pictures get through too: {waiting}");
        assert!(slowest < RTT / 2 + Duration::from_millis(70), "{slowest:?}");
    }

    /// Larger pictures come less often, or after a change of scene.
    #[test]
    fn voice_does_not_wait_behind_a_large_picture() {
        let mut queue = Queue::new(Instant::now(), PACKET as u16);
        let (delays, _) = call(&mut queue, 20, 125_000.0, &[9_000]);
        let slowest = delays[delays.len() * 95 / 100];
        assert!(slowest < RTT / 2 + Duration::from_millis(60), "{slowest:?}");
    }

    #[test]
    fn a_slow_path_which_loses_nothing_keeps_a_short_queue() {
        let mut path = Path::new();
        // The first second finds out what fits.
        let round_trip = path.run(1, 62_500.0, RTT);
        assert!(round_trip < Duration::from_millis(450), "{round_trip:?}");
        for _ in 0..20 {
            let round_trip = path.run(1, 62_500.0, RTT);
            assert!(round_trip < Duration::from_millis(200), "{round_trip:?}");
        }
        // Not by sending next to nothing: the path stays in use.
        let before = path.number;
        path.run(10, 62_500.0, RTT);
        let used = (path.number - before) as f64 * PACKET as f64 / 10.0 / 62_500.0;
        assert!(used > 0.8, "{used}");
    }

    #[test]
    fn more_room_is_taken_when_there_is_more() {
        let mut path = Path::new();
        path.run(10, 62_500.0, RTT);
        let before = path.number;
        path.run(10, 2_500_000.0, RTT);
        let rate = (path.number - before) as f64 * PACKET as f64 / 10.0;
        assert!(rate > 1_000_000.0, "{rate}");
    }

    #[test]
    fn a_longer_path_is_not_taken_for_a_queue_for_ever() {
        let mut path = Path::new();
        path.run(5, 2_500_000.0, RTT);
        path.run(5, 2_500_000.0, 5 * RTT);
        let before = path.number;
        path.run(5, 2_500_000.0, 5 * RTT);
        let rate = (path.number - before) as f64 * PACKET as f64 / 5.0;
        assert!(rate > 250_000.0, "{rate}");
    }
}
