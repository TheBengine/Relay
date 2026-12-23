// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/animation/waapi/transforms/TransformAnimation

//! `x`, `scale` and the like are one property for the browser. All that move at a time are put
//! into one animation of `transform`; it is made again when one of them starts, stops or arrives.

use super::css;
use super::frame::now;
use super::native::{Native, Timing};
use super::solve::linear;
use super::track::{Phase, Track};
use super::transition::{Ease, Repeat};
use super::visual::Moving;
use super::Val;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::Str;

#[derive(Default)]
pub(crate) struct Group {
    native: RefCell<Option<Native>>,
    asked: Cell<bool>,
    /// Something else writes a part of the transform all the time: moved by script from now on.
    by_script: Cell<bool>,
    last_churn: Cell<Option<f64>>,
}

/// Most pictures an animation is made of when it is no single curve.
const MOST: f64 = 60.0;

impl Group {
    /// A part that the browser does not move was written.
    pub(crate) fn value_changed(&self, moving: &Rc<Moving>, name: &Str) {
        if self.native.borrow().is_none() || self.asked.get() || moving.entry(name).is_some_and(|entry| entry.value.is_animating()) {
            return;
        }
        let now = now();
        if self.last_churn.replace(Some(now)).is_some_and(|last| now - last < 100.0) {
            self.by_script.set(true);
        }
        moving.regroup();
    }

    /// Shows what is written in the style until this task is over.
    pub(crate) fn pause(&self, moving: &Rc<Moving>) {
        let native = self.native.take();
        if native.is_some() {
            moving.write_transform();
            moving.regroup();
        }
    }
    /// Goes on by script.
    pub(crate) fn demote(&self, moving: &Rc<Moving>) {
        let native = self.native.take();
        self.by_script.set(true);
        if native.is_some() {
            moving.build();
        }
    }
    pub(crate) fn end(&self) {
        drop(self.native.take());
    }
}

impl Moving {
    /// Makes the animation again after what runs now.
    pub(crate) fn regroup(self: &Rc<Self>) {
        if !self.group.asked.replace(true) {
            let weak = Rc::downgrade(self);
            view::queue_microtask(move || {
                if let Some(moving) = weak.upgrade() {
                    moving.group.asked.set(false);
                    moving.build();
                }
            });
        }
    }

    fn grouped(&self) -> Vec<Rc<Track>> {
        let tracks = self.entries().into_iter().filter_map(|entry| entry.value.track());
        tracks.filter(|track| track.phase.get() == Phase::Group).collect()
    }

    fn build(self: &Rc<Self>) {
        let now = now();
        for track in self.grouped() {
            if track.ends() <= now + 1.0 {
                track.finish();
            }
        }
        // What it has just told may have started others.
        let tracks = self.grouped();
        if tracks.is_empty() {
            let old = self.group.native.take();
            self.group.by_script.set(false);
            if old.is_some() {
                self.write_transform();
            }
            return;
        }
        let weak = Rc::downgrade(self);
        let finished = move || {
            if let Some(moving) = weak.upgrade() {
                moving.build();
            }
        };
        let made = match self.element() {
            Some(element) if !self.group.by_script.get() && !self.projection.is_projecting() => {
                self.one_curve(&tracks).or_else(|| self.pictures(&tracks, now)).and_then(|(frames, times, eases, timing)| {
                    Native::new(&element, &[("transform".into(), frames)], times.as_deref(), &eases, timing, finished)
                })
            }
            _ => None,
        };
        let failed = made.is_none();
        let old = self.group.native.replace(made);
        if failed {
            tracks.iter().for_each(|track| track.by_frames());
            if old.is_some() {
                self.write_transform();
            }
        }
        drop(old);
    }

    /// The transform with the values that `at` gives for those that move.
    fn picture(&self, tracks: &[Rc<Track>], at: impl Fn(&Track) -> Option<Val>) -> Str {
        let parts: Vec<String> = css::TRANSFORMS
            .iter()
            .filter_map(|name| match tracks.iter().find(|track| track.name == **name) {
                Some(track) => at(track).map(|value| css::function(name, &value)),
                None => self.current(name).filter(|value| !css::is_at_rest(name, value)).map(|value| css::function(name, &value)),
            })
            .collect();
        parts.join(" ").into()
    }

    /// All go the same way at the same time: the browser works the curve out itself.
    fn one_curve(&self, tracks: &[Rc<Track>]) -> Option<Animation> {
        let first = tracks.first()?;
        let way = first.way.borrow().clone()?;
        let (times, eases) = way.as_frames()?;
        let options = &first.options;
        if options.repeat_delay != 0.0 || options.repeat_type == Some(Repeat::Mirror) {
            return None;
        }
        let alike = tracks.iter().all(|track| {
            track.way.borrow().as_ref().and_then(|way| Some(way.as_frames()? == (times, eases))).unwrap_or(false)
                && (track.starts() - first.starts()).abs() <= 1.0
                && track.options.repeat == options.repeat
                && track.options.repeat_type == options.repeat_type
        });
        if !alike || way.once <= 0.0 || times.windows(2).any(|pair| pair[1] <= pair[0]) {
            return None;
        }
        let frames = (0..times.len()).map(|step| self.picture(tracks, |track| track.frames.borrow().get(step).cloned().flatten()));
        let css_ease = |ease: &Ease| match ease {
            Ease::Linear | Ease::EaseIn | Ease::EaseOut | Ease::EaseInOut | Ease::Bezier(..) => ease.css(way.once),
            other => linear(|p| other.at(p), way.once),
        };
        Some((
            frames.collect(),
            Some(times.iter().map(|time| time / way.once).collect()),
            eases.iter().map(css_ease).collect(),
            Timing {
                start: first.starts(),
                delay: 0.0,
                duration: way.once,
                turns: options.repeat + 1.0,
                back: options.repeat_type == Some(Repeat::Reverse),
            },
        ))
    }

    /// Different ways: enough pictures of it until the first of them arrives.
    fn pictures(&self, tracks: &[Rc<Track>], now: f64) -> Option<Animation> {
        let end = tracks.iter().map(|track| track.ends()).fold(f64::INFINITY, f64::min);
        if !end.is_finite() || end <= now {
            return None;
        }
        let mut times = vec![now, end];
        for track in tracks {
            // It stands still while it is delayed.
            let from = track.starts().clamp(now, end);
            let step = ((end - from) / MOST).max(8.0);
            let mut time = from;
            while time < end {
                times.push(time);
                time += step;
            }
        }
        times.sort_by(f64::total_cmp);
        times.dedup_by(|b, a| *b - *a < 1.0);
        let span = end - now;
        let frames = times.iter().map(|time| self.picture(tracks, |track| track.at(*time))).collect();
        let mut offsets: Vec<f64> = times.iter().map(|time| (time - now) / span).collect();
        if let Some(last) = offsets.last_mut() {
            *last = 1.0;
        }
        let timing = Timing { start: now, delay: 0.0, duration: span, turns: 1.0, back: false };
        Some((frames, Some(offsets), vec!["linear".into()], timing))
    }
}

type Animation = (Vec<Str>, Option<Vec<f64>>, Vec<String>, Timing);
