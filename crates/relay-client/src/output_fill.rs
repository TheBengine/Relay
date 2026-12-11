//! How much sound Relay keeps queued in the Windows shared-mode output buffer.
//!
//! Windows takes one engine period from the buffer on each pass and then
//! signals the stream. Everything queued beyond that one period is sound that
//! is already final but not yet heard: pure delay. Filling the whole buffer
//! (the usual way, and Relay's until now) keeps `buffer - period` standing:
//! 369 frames, 8.4 ms, on a Scarlett Solo (period 309, buffer 678 at
//! 44.1 kHz; measured 2026-12-10, `docs/voice-delay-output-buffer-20261210.md`).
//!
//! The short fill keeps one period queued, and never less than 2.5 ms, the
//! smallest reserve Relay's own playback queue runs on. If Windows ever takes
//! a pass before Relay has refilled, the fill grows by one period, up to the
//! full buffer, so a PC that cannot keep up ends where it was before. Later
//! streams start from what was learned (`resume`) until Relay is restarted.

/// What the stream does at one device event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Ask the mixer for this many frames.
    Render(u32),
    /// Windows took a pass with nothing new queued. Add this many silent
    /// frames so the next periods have more room, then wait for the next event.
    Pad(u32),
    /// Nothing to write.
    Wait,
}

pub(crate) struct OutputFill {
    period: u32,
    buffer: u32,
    target: u32,
    short: bool,
    /// Ordinary refills in a row; a full queue during start-up is not a miss.
    steady: u32,
    raised: u32,
}

/// A full queue only counts as a missed pass after this many ordinary refills.
const SETTLED: u32 = 4;

impl OutputFill {
    /// `period` and `buffer` in frames at `rate`, as Windows reports them.
    pub(crate) fn new(short: bool, period: u32, buffer: u32, rate: u32) -> Self {
        // 2.5 ms in whole periods, rounded up; never more than the buffer.
        let floor = rate.div_ceil(400);
        let sane = period > 0 && rate > 0 && period <= buffer;
        let short = short && sane;
        let target = if short {
            period
                .saturating_mul(floor.div_ceil(period).max(1))
                .min(buffer)
        } else {
            buffer
        };
        Self {
            period,
            buffer,
            target,
            short,
            steady: 0,
            raised: 0,
        }
    }

    /// Start where an earlier stream ended: `raised` is that stream's
    /// `raised()`. Without this, a PC that needs more queued would have one
    /// missed pass at the start of every call before the fill grew again.
    pub(crate) fn resume(mut self, raised: u32) -> Self {
        if self.short {
            self.target = self
                .target
                .saturating_add(self.period.saturating_mul(raised))
                .min(self.buffer);
            self.raised = raised;
        }
        self
    }

    /// Frames queued right after a write, and the silence queued before start.
    pub(crate) fn target(&self) -> u32 {
        self.target
    }

    /// How many times a missed pass made the fill grow.
    pub(crate) fn raised(&self) -> u32 {
        self.raised
    }

    /// `queued` is what Windows still holds (`GetCurrentPadding`).
    pub(crate) fn on_event(&mut self, queued: u32) -> Step {
        if queued < self.target {
            self.steady = self.steady.saturating_add(1);
            return Step::Render(self.target - queued);
        }
        // Nothing was taken since the last write. With the short fill that
        // means Windows' pass came first and found the queue empty.
        let missed = self.short && self.steady >= SETTLED && self.target < self.buffer;
        self.steady = 0;
        if !missed {
            return Step::Wait;
        }
        self.target = self.target.saturating_add(self.period).min(self.buffer);
        self.raised += 1;
        match self.target.saturating_sub(queued) {
            0 => Step::Wait,
            frames => Step::Pad(frames),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Scarlett Solo measured on 2026-12-10: 7.007 ms period, 15.4 ms buffer.
    const SCARLETT: (u32, u32, u32) = (309, 678, 44_100);

    fn steady(fill: &mut OutputFill, events: u32) {
        for _ in 0..events {
            let queued = fill.target() - fill.period;
            assert_eq!(fill.on_event(queued), Step::Render(fill.period));
        }
    }

    #[test]
    fn the_full_fill_tops_the_whole_buffer_up_as_before() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(false, period, buffer, rate);
        assert_eq!(fill.target(), 678);
        // Windows took one period; Relay writes one period back.
        assert_eq!(fill.on_event(369), Step::Render(309));
        // A larger gap is refilled in one go, a full buffer is left alone.
        assert_eq!(fill.on_event(60), Step::Render(618));
        assert_eq!(fill.on_event(678), Step::Wait);
        assert_eq!(fill.raised(), 0);
    }

    #[test]
    fn the_full_fill_never_grows_or_pads_however_often_the_buffer_is_full() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(false, period, buffer, rate);
        steady(&mut fill, 20);
        for _ in 0..5 {
            assert_eq!(fill.on_event(678), Step::Wait);
        }
        assert_eq!((fill.target(), fill.raised()), (678, 0));
    }

    #[test]
    fn the_short_fill_keeps_one_period_queued() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate);
        assert_eq!(fill.target(), 309);
        // Windows has taken the whole period by the time it signals.
        for _ in 0..1000 {
            assert_eq!(fill.on_event(0), Step::Render(309));
        }
        // 369 frames, 8.4 ms, less than the full fill holds.
        assert_eq!(buffer - fill.target(), 369);
        assert_eq!(fill.raised(), 0);
    }

    #[test]
    fn the_short_fill_never_holds_less_than_two_and_a_half_ms() {
        // Whole periods only, because Windows takes a whole period per pass.
        for (period, buffer, rate, expected) in [
            (48, 480, 44_100, 144),   // 1.09 ms periods: three of them, 3.3 ms
            (120, 480, 48_000, 120),  // exactly 2.5 ms
            (128, 384, 48_000, 128),  // 2.67 ms
            (144, 432, 48_000, 144),  // 3 ms
            (480, 1056, 48_000, 480), // the usual 10 ms
            (96, 192, 96_000, 288),   // would be three periods ...
        ] {
            let fill = OutputFill::new(true, period, buffer, rate);
            // ... but never more than the buffer holds.
            assert_eq!(fill.target(), expected.min(buffer), "{period}/{buffer}/{rate}");
            assert!(fill.target() * 400 >= rate.min(buffer * 400), "{period}/{buffer}/{rate}");
        }
    }

    #[test]
    fn the_short_fill_refills_only_what_windows_took() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate);
        assert_eq!(fill.on_event(100), Step::Render(209));
    }

    #[test]
    fn a_missed_pass_grows_the_short_fill_by_one_period_with_silence() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate);
        steady(&mut fill, 10);
        // Relay refilled after Windows' next pass: the period it wrote is
        // still queued when that pass's signal is handled.
        assert_eq!(fill.on_event(309), Step::Pad(309));
        assert_eq!((fill.target(), fill.raised()), (618, 1));
        // From now on one more period stands queued, and each event still
        // asks the mixer for exactly one period.
        for _ in 0..100 {
            assert_eq!(fill.on_event(309), Step::Render(309));
        }
        assert_eq!(fill.raised(), 1);
    }

    #[test]
    fn repeated_misses_end_at_the_full_buffer_and_stay_there() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate);
        steady(&mut fill, 10);
        assert_eq!(fill.on_event(309), Step::Pad(309));
        steady(&mut fill, 10);
        // 618 + 309 would not fit: the fill becomes the whole buffer.
        assert_eq!(fill.on_event(618), Step::Pad(60));
        assert_eq!((fill.target(), fill.raised()), (678, 2));
        steady(&mut fill, 10);
        // Exactly today's behaviour from here on.
        assert_eq!(fill.on_event(678), Step::Wait);
        assert_eq!(fill.on_event(369), Step::Render(309));
        assert_eq!((fill.target(), fill.raised()), (678, 2));
    }

    #[test]
    fn a_full_queue_while_the_stream_starts_is_not_a_miss() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate);
        // An event before Windows has taken anything.
        assert_eq!(fill.on_event(309), Step::Wait);
        steady(&mut fill, 2);
        assert_eq!(fill.on_event(309), Step::Wait);
        assert_eq!((fill.target(), fill.raised()), (309, 0));
        // After a steady run the same reading is a missed pass.
        steady(&mut fill, 4);
        assert_eq!(fill.on_event(309), Step::Pad(309));
    }

    #[test]
    fn driver_values_that_make_no_sense_fall_back_to_the_full_buffer() {
        for (period, buffer, rate) in [(0, 678, 44_100), (309, 678, 0), (800, 678, 44_100)] {
            let mut fill = OutputFill::new(true, period, buffer, rate);
            assert_eq!(fill.target(), buffer);
            assert_eq!(fill.on_event(buffer), Step::Wait);
            assert_eq!(fill.raised(), 0);
        }
        // More queued than the target is never an underflow.
        let mut fill = OutputFill::new(true, 309, 678, 44_100);
        assert_eq!(fill.on_event(400), Step::Wait);
    }

    #[test]
    fn a_stream_after_one_that_missed_starts_with_the_fill_it_ended_on() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate).resume(1);
        assert_eq!((fill.target(), fill.raised()), (618, 1));
        // One more period stands queued from the first event on.
        for _ in 0..100 {
            assert_eq!(fill.on_event(309), Step::Render(309));
        }
        assert_eq!((fill.target(), fill.raised()), (618, 1));
    }

    #[test]
    fn a_resumed_fill_grows_on_from_where_it_was_and_never_past_the_buffer() {
        let (period, buffer, rate) = SCARLETT;
        let mut fill = OutputFill::new(true, period, buffer, rate).resume(1);
        steady(&mut fill, 10);
        assert_eq!(fill.on_event(618), Step::Pad(60));
        assert_eq!((fill.target(), fill.raised()), (678, 2));
        // More than fits is the whole buffer: exactly the full fill.
        let mut fill = OutputFill::new(true, period, buffer, rate).resume(40);
        assert_eq!((fill.target(), fill.raised()), (678, 40));
        steady(&mut fill, 10);
        assert_eq!(fill.on_event(678), Step::Wait);
        assert_eq!((fill.target(), fill.raised()), (678, 40));
    }

    #[test]
    fn resuming_with_nothing_learned_or_with_the_full_fill_changes_nothing() {
        let (period, buffer, rate) = SCARLETT;
        let fill = OutputFill::new(true, period, buffer, rate).resume(0);
        assert_eq!((fill.target(), fill.raised()), (309, 0));
        // The full fill has nothing to learn and reports nothing learned.
        let fill = OutputFill::new(false, period, buffer, rate).resume(3);
        assert_eq!((fill.target(), fill.raised()), (678, 0));
        // Driver values that make no sense already fell back to the full fill.
        let fill = OutputFill::new(true, 0, buffer, rate).resume(3);
        assert_eq!((fill.target(), fill.raised()), (678, 0));
    }
}
