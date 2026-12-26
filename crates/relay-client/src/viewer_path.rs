//! How much picture the slowest viewer's connection takes.
//!
//! WebRTC measures only our own way to the video server. When a viewer's way
//! from there takes less than we send, that viewer gets a new picture every few
//! seconds, however good our connection is. What we can see of it: a viewer who
//! cannot go on asks for a key frame, and the server passes that on. Servers and
//! viewers of every version do so.
//!
//! That is late: the viewer has stood still for three seconds by then. A server
//! which reaches the viewer through iroh sees pictures wait at once, and what
//! gets through. It says so (`behind`), and nothing has to be left out.
use std::time::{Duration, Instant};

/// This long without a request, and everybody is well again.
const TOGETHER: Duration = Duration::from_secs(10);
/// Whoever opens a share needs one key frame. Whoever cannot go on asks every
/// three or four seconds and does not stop: requests with no longer pause than
/// this between them, for this long.
const PAUSE: Duration = Duration::from_secs(5);
const STUCK: Duration = Duration::from_millis(5_500);
/// What was sent before a change is still on its way for this long.
const SETTLE: Duration = Duration::from_secs(5);
/// Someone who joins needs one key frame.
const JOINING: Duration = Duration::from_secs(4);
/// A higher rate is tried after this long without requests, and twice as long
/// after every time it was too much.
const TRY_MORE_AFTER: Duration = Duration::from_secs(15);
const TRY_MORE_AT_MOST: Duration = Duration::from_secs(300);
/// A higher rate shows nothing while less than this much of it is used. Then a
/// raise waits longer, but does come: a small picture never uses all it may.
const USED_PERCENT: u64 = 70;
const UNUSED_WAIT: Duration = Duration::from_secs(60);
/// A change reaches the server's queue within this time.
const QUEUE_SETTLES: Duration = Duration::from_secs(1);
/// Two reports this close together: the first change was not enough.
const STILL_BEHIND: Duration = Duration::from_secs(3);
/// Readable text at a few pictures per second still fits in this.
const LEAST: u64 = 200_000;

pub(crate) struct ViewerPath {
    /// What was chosen, in bits per second. The limit never goes above it.
    chosen: u64,
    limit: Option<u64>,
    /// The rate that worked before the higher one being tried now.
    worked: Option<u64>,
    /// After a change a single request is enough to act on.
    alert: bool,
    /// The first and the last of the requests which go on now.
    requests: Option<(Instant, Instant)>,
    ignore_until: Instant,
    clean_since: Instant,
    try_more_after: Duration,
    /// The last time the server said that pictures wait.
    behind: Option<Instant>,
}

impl ViewerPath {
    pub(crate) fn new(chosen: u64, now: Instant) -> Self {
        Self {
            chosen,
            limit: None,
            worked: None,
            alert: false,
            requests: None,
            ignore_until: now + JOINING,
            clean_since: now,
            try_more_after: TRY_MORE_AFTER,
            behind: None,
        }
    }

    /// Bits per second which reach everybody, or `None` without a known limit.
    pub(crate) fn limit(&self) -> Option<u64> {
        self.limit
    }

    /// Someone joined or keys changed: key frames are asked for either way.
    pub(crate) fn expect_requests(&mut self, now: Instant) {
        self.ignore_until = self.ignore_until.max(now + JOINING);
    }

    /// The server says pictures wait for a viewer, who gets `takes` bits per
    /// second. Less than that also empties the queue.
    pub(crate) fn behind(&mut self, takes: u64, now: Instant) {
        let last = self.behind.map(|at| now.saturating_duration_since(at));
        if last.is_some_and(|ago| ago < QUEUE_SETTLES) {
            return;
        }
        self.behind = Some(now);
        let (at, fits) = (self.limit.unwrap_or(self.chosen), takes * 3 / 4);
        let limit = if fits < at {
            fits
        } else if last.is_some_and(|ago| ago < STILL_BEHIND) {
            // Something else is on that way too, or the encoder sends more.
            at * 4 / 5
        } else {
            // One large picture, which waits once.
            return;
        };
        if self.worked.take().is_some() {
            self.try_more_after = (self.try_more_after * 2).min(TRY_MORE_AT_MOST);
        }
        self.limit = Some(limit.max(LEAST).min(self.chosen));
        self.requests = None;
        self.ignore_until = self.ignore_until.max(now + SETTLE);
        self.clean_since = now;
    }

    /// Called for every sample: whether key frames were asked for since the
    /// last one, and the bits per second sent meanwhile.
    pub(crate) fn observe(&mut self, asked: bool, sent: u64, now: Instant) {
        if asked && now >= self.ignore_until {
            let first = match self.requests {
                Some((first, last)) if now.saturating_duration_since(last) <= PAUSE => first,
                _ => now,
            };
            self.requests = Some((first, now));
            self.clean_since = now;
        }
        let stuck = self.requests.is_some_and(|(first, last)| {
            last == now && (self.alert || last.saturating_duration_since(first) >= STUCK)
        });
        let clean = now.saturating_duration_since(self.clean_since);
        if stuck {
            if let Some(worked) = self.worked.take() {
                self.limit = Some(worked);
                self.try_more_after = (self.try_more_after * 2).min(TRY_MORE_AT_MOST);
            } else if sent > LEAST {
                // Less than that already: the rate is not what is wrong.
                let now_at = self.limit.map_or(sent, |limit| limit.min(sent));
                self.limit = Some((now_at / 2).max(LEAST).min(self.chosen));
            }
            self.requests = None;
            self.alert = true;
            self.ignore_until = now + SETTLE;
            self.clean_since = now + SETTLE;
        } else if let Some(limit) = self.limit.filter(|limit| {
            let used = sent * 100 >= limit * USED_PERCENT;
            clean >= if used { self.try_more_after } else { self.try_more_after.max(UNUSED_WAIT) }
        }) {
            self.worked = Some(limit);
            self.limit = Some(limit * 3 / 2).filter(|more| *more < self.chosen);
            self.alert = true;
            self.clean_since = now;
        } else if clean >= TOGETHER {
            self.alert = false;
            self.worked = None;
            if self.limit.is_none() {
                self.try_more_after = TRY_MORE_AFTER;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A share of `chosen` to a viewer whose way takes `takes`, for `seconds`.
    /// Above that the viewer asks about every four seconds, as measured with a
    /// real server and viewer. Returns the rate sent in every two seconds.
    fn share(path: &mut ViewerPath, chosen: u64, takes: u64, start: Instant, seconds: u64) -> Vec<u64> {
        (0..seconds / 2)
            .map(|n| {
                let sent = path.limit().unwrap_or(chosen);
                path.observe(sent > takes && n % 2 == 0, sent, start + Duration::from_secs(n * 2));
                sent
            })
            .collect()
    }

    #[test]
    fn a_slow_viewer_gets_what_fits_within_half_a_minute() {
        let start = Instant::now();
        let mut path = ViewerPath::new(950_000, start);
        let sent = share(&mut path, 950_000, 400_000, start, 30);
        assert!(*sent.last().unwrap() <= 400_000, "{sent:?}");
        assert!(*sent.last().unwrap() >= LEAST);
    }

    #[test]
    fn a_large_share_comes_down_step_by_step() {
        let start = Instant::now();
        let mut path = ViewerPath::new(8_000_000, start);
        let sent = share(&mut path, 8_000_000, 400_000, start, 60);
        assert!(*sent.last().unwrap() <= 400_000, "{sent:?}");
    }

    #[test]
    fn a_higher_rate_is_tried_ever_less_often() {
        let start = Instant::now();
        let mut path = ViewerPath::new(950_000, start);
        let sent = share(&mut path, 950_000, 400_000, start, 1200);
        let after = |from: usize| sent[from..].iter().filter(|rate| **rate > 400_000).count();
        assert!(after(30) * 100 / (sent.len() - 30) < 8, "too much is sent rarely");
        assert!(after(300) <= after(30) / 2, "and less and less");
        assert!(sent[30..].iter().all(|rate| *rate >= LEAST));
    }

    /// The share between the two homes on 22 December: 230 kbit/s were sent, and
    /// the limit rose to four times that until a larger picture was chosen.
    #[test]
    fn a_limit_which_is_not_used_does_not_climb() {
        let start = Instant::now();
        let mut path = ViewerPath::new(4_000_000, start);
        for (second, sent) in [(6, 604_000), (10, 604_000), (14, 604_000)] {
            path.observe(true, sent, start + Duration::from_secs(second));
        }
        assert_eq!(path.limit(), Some(302_000));
        for second in 15..60 {
            path.observe(false, 200_000, start + Duration::from_secs(second));
        }
        assert_eq!(path.limit(), Some(302_000));
        for second in 60..90 {
            path.observe(false, 200_000, start + Duration::from_secs(second));
        }
        assert_eq!(path.limit(), Some(453_000), "but it is tried now and then");
    }

    #[test]
    fn what_the_server_sees_is_used_at_once() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut path = ViewerPath::new(4_000_000, start);
        path.behind(6_000_000, after(0));
        assert_eq!(path.limit(), None, "one large picture on a fast connection");
        path.behind(400_000, after(5_000));
        assert_eq!(path.limit(), Some(300_000));
        path.behind(400_000, after(5_500));
        assert_eq!(path.limit(), Some(300_000), "the change is still on its way");
        path.behind(400_000, after(7_000));
        assert_eq!(path.limit(), Some(240_000), "it was not enough");
        path.behind(400_000, after(20_000));
        assert_eq!(path.limit(), Some(240_000), "a single large picture");
        path.behind(100_000, after(30_000));
        assert_eq!(path.limit(), Some(LEAST));
    }

    #[test]
    fn everything_comes_back_when_the_way_is_free_again() {
        let start = Instant::now();
        let mut path = ViewerPath::new(4_000_000, start);
        share(&mut path, 4_000_000, 400_000, start, 40);
        assert!(path.limit().is_some());
        share(&mut path, 4_000_000, u64::MAX, start + Duration::from_secs(40), 180);
        assert_eq!(path.limit(), None);
    }

    #[test]
    fn joining_and_single_requests_change_nothing() {
        let start = Instant::now();
        let mut path = ViewerPath::new(4_000_000, start);
        for second in 0..300u64 {
            let now = start + Duration::from_secs(second);
            if second % 20 == 0 {
                path.expect_requests(now);
            }
            // A newcomer's request and its repetition, and a lost one later.
            path.observe([1, 3, 15].contains(&(second % 20)), 4_000_000, now);
            assert_eq!(path.limit(), None, "after {second} s");
        }
    }

    /// Measured with a real server: every opening is one request, now and then on
    /// both sides of a sample. Two within ten seconds halved the share on a
    /// perfect line, and it stayed small for over two minutes.
    #[test]
    fn viewers_who_open_the_share_change_nothing() {
        for samples in [&[5, 6][..], &[5, 8], &[4, 5, 8, 9]] {
            let start = Instant::now();
            let mut path = ViewerPath::new(4_000_000, start);
            for sample in 0..150u64 {
                let asked = samples.contains(&(sample % 12));
                path.observe(asked, 4_000_000, start + Duration::from_secs(sample * 2));
                assert_eq!(path.limit(), None, "{samples:?} after {} s", sample * 2);
            }
        }
    }

    /// The samples in which someone behind 400 kbit/s asked a real server, and
    /// the same for slower and faster asking.
    #[test]
    fn a_viewer_who_goes_on_asking_is_noticed() {
        for pattern in [&[true, true, false][..], &[true, false], &[true]] {
            let start = Instant::now();
            let mut path = ViewerPath::new(4_000_000, start);
            let noticed = (0..20u64).find(|sample| {
                let asked = pattern[*sample as usize % pattern.len()];
                path.observe(asked, 4_000_000, start + Duration::from_secs(6 + sample * 2));
                path.limit().is_some()
            });
            assert!(noticed.is_some_and(|sample| sample <= 4), "{pattern:?}: {noticed:?}");
        }
    }

    #[test]
    fn a_still_picture_is_not_made_worse_for_a_lossy_viewer() {
        let start = Instant::now();
        let mut path = ViewerPath::new(4_000_000, start);
        for second in 0..60 {
            path.observe(true, 60_000, start + Duration::from_secs(second));
        }
        assert_eq!(path.limit(), None);
    }
}
