// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Scroller.tsx (ScrollerHandle and the spring behind it)

use super::use_scroller_thumb::ScrollerThumb;
use super::ScrollAxis;
use crate::accessibility::accessibility;
use crate::hooks::swipe_velocity::now;
use view::prelude::*;

/// `scrollTop`, `offsetHeight`... of the box that scrolls; all zero while it is not on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollerState {
    pub scroll_top: f64,
    pub scroll_height: f64,
    pub offset_height: f64,
    pub scroll_left: f64,
    pub scroll_width: f64,
    pub offset_width: f64,
}

/// How to get there. `Glide::JUMP`, `Glide::ANIMATED` (which jumps too when the
/// user wants no motion), `Glide::ANIMATED.then(|| ...)`; `animate.into()` from a `bool`.
#[derive(Clone, Default, PartialEq)]
pub struct Glide {
    pub animate: bool,
    pub callback: Option<Callback>,
}

impl Glide {
    pub const JUMP: Glide = Glide { animate: false, callback: None };
    pub const ANIMATED: Glide = Glide { animate: true, callback: None };

    /// Called on arrival, at once after a jump, and never when something else interrupts it.
    pub fn then(self, callback: impl Fn() + 'static) -> Self {
        Self { callback: Some(Callback::new(move |()| callback())), ..self }
    }
}
impl From<bool> for Glide {
    fn from(animate: bool) -> Self {
        Self { animate, callback: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alignment {
    Start,
    Center,
    End,
    /// Moves only as far as needed, and not at all when it is in view.
    Nearest,
}

/// `Reveal { padding: 8.0, ..Reveal::default() }`.
#[derive(Clone, Default, PartialEq)]
pub struct Reveal {
    pub prefer_start_edge: bool,
    pub alignment: Option<Alignment>,
    pub padding: f64,
    pub animate: bool,
    pub callback: Option<Callback>,
}

/// What a component does with a [`super::Scroller`] it shows:
/// ```ignore
/// let scroller = use_scroller();
/// jsx! { <Scroller handle={scroller}>...</Scroller> }
/// scroller.scroll_to(0.0, Glide::ANIMATED);
/// ```
/// `Copy`. While the scroller is not on the page nothing moves and callbacks are called at once.
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollerHandle(Ref<Option<Mover>>);

pub fn use_scroller() -> ScrollerHandle {
    ScrollerHandle(use_ref(|| None))
}

#[derive(Clone, Copy)]
struct SpringConfig {
    stiffness: f64,
    damping: f64,
    mass: f64,
    precision: f64,
    max_duration_ms: f64,
}

const DEFAULT_SPRING: SpringConfig =
    SpringConfig { stiffness: 520.0, damping: 70.0, mass: 1.0, precision: 0.5, max_duration_ms: 1400.0 };

pub(super) struct Spring {
    velocity: f64,
    last_time: f64,
    start_time: f64,
    target: f64,
    callback: Option<Callback>,
    _frame: Option<Frame>,
}

/// Moves one scrolling box.
#[derive(Clone, Copy)]
pub(super) struct Mover {
    pub orientation: ScrollAxis,
    pub scroll_ref: Ref<Option<HtmlElement>>,
    pub thumb: ScrollerThumb,
    pub spring: Ref<Option<Spring>>,
}

fn call(callback: Option<Callback>) {
    if let Some(callback) = callback {
        callback.run();
    }
}

impl Mover {
    fn max_scroll(self, node: &HtmlElement) -> f64 {
        let size = self.orientation.pick(node.scroll_width(), node.scroll_height());
        (f64::from(size) - self.orientation.offset_size(node)).max(0.0)
    }

    pub fn position(self, node: &HtmlElement) -> f64 {
        self.orientation.scroll_position(node)
    }

    pub fn set_position(self, node: &HtmlElement, value: f64) {
        self.orientation.set_scroll_position(node, value);
        self.thumb.refresh();
    }

    fn clamp(self, node: &HtmlElement, value: f64) -> f64 {
        value.min(self.max_scroll(node)).max(0.0)
    }

    pub fn cancel(self) {
        drop(self.spring.take());
    }

    fn spring_to(self, node: &HtmlElement, target: f64, callback: Option<Callback>) {
        self.cancel();
        let start = now();
        let target = self.clamp(node, target);
        self.spring.set(Some(Spring { velocity: 0.0, last_time: start, start_time: start, target, callback, _frame: None }));
        let node = node.clone();
        let frame = Frame::each(move |time| self.step(&node, time, DEFAULT_SPRING));
        self.spring.update(|spring| {
            if let Some(spring) = spring {
                spring._frame = Some(frame);
            }
        });
    }

    /// One frame of the way; answers whether there is more.
    fn step(self, node: &HtmlElement, time: f64, config: SpringConfig) -> bool {
        let max = self.max_scroll(node);
        let x = self.position(node);
        let Some((next, displacement, velocity, elapsed)) = self.spring.update(|spring| {
            let spring = spring.as_mut()?;
            spring.target = spring.target.min(max).max(0.0);
            let dt = ((time - spring.last_time) / 1000.0).min(0.04).max(0.0);
            spring.last_time = time;
            let displacement = spring.target - x;
            let a = (config.stiffness * displacement - config.damping * spring.velocity) / config.mass;
            spring.velocity += a * dt;
            Some((x + spring.velocity * dt, displacement, spring.velocity, time - spring.start_time))
        }) else {
            return false;
        };
        self.set_position(node, self.clamp(node, next));
        let settled = displacement.abs() <= config.precision && velocity.abs() <= config.precision;
        if !settled && elapsed < config.max_duration_ms {
            return true;
        }
        let Some(target) = self.spring.with(|spring| spring.as_ref().map(|spring| spring.target)) else { return false };
        self.set_position(node, self.clamp(node, target));
        call(self.spring.take().and_then(|spring| spring.callback));
        false
    }

    fn scroll_to(self, node: &HtmlElement, to: f64, how: Glide) {
        // One pixel past the end, so that a fraction of a pixel does not remain.
        let max = self.max_scroll(node);
        let to = if to >= max { max + 1.0 } else { to.max(0.0) };
        if !how.animate || !rx::untracked(|| accessibility().use_smooth_scrolling()) {
            self.cancel();
            self.set_position(node, to);
            call(how.callback);
        } else {
            self.spring_to(node, to, how.callback);
        }
    }
}

impl ScrollerHandle {
    pub(super) fn set(self, mover: Option<Mover>) {
        self.0.set(mover);
    }

    fn mover(self) -> Option<(Mover, HtmlElement)> {
        let mover = self.0.get()?;
        Some((mover, mover.scroll_ref.get()?))
    }

    /// `getViewportElement()`: the element that scrolls.
    pub fn viewport(self) -> Option<HtmlElement> {
        self.mover().map(|(_, node)| node)
    }

    /// `readViewportMetrics()`.
    pub fn metrics(self) -> ScrollerState {
        self.viewport().map_or_else(ScrollerState::default, |node| ScrollerState::of(&node))
    }

    /// Stops an animation where it is.
    pub fn cancel_scroll(self) {
        if let Some(mover) = self.0.get() {
            mover.cancel();
        }
    }

    pub fn scroll_to(self, to: f64, how: impl Into<Glide>) {
        let how = how.into();
        match self.mover() {
            Some((mover, node)) => mover.scroll_to(&node, to, how),
            None => call(how.callback),
        }
    }

    /// Puts the content somewhere else without a visible stop of an animation
    /// that is under way: its target moves along.
    pub fn merge_to(self, to: f64, callback: Option<Callback>) {
        if let Some((mover, node)) = self.mover() {
            let merged = mover.clamp(&node, to);
            let delta = merged - mover.position(&node);
            mover.set_position(&node, merged);
            mover.spring.update(|spring| {
                if let Some(spring) = spring {
                    spring.target += delta;
                }
            });
        }
        call(callback);
    }

    pub fn reveal_range(self, start: f64, end: f64, how: Reveal) {
        let Reveal { prefer_start_edge, alignment, padding, animate, callback } = how;
        let Some((mover, node)) = self.mover() else { return call(callback) };
        let position = mover.position(&node);
        let viewport = mover.orientation.offset_size(&node);
        let alignment = alignment.unwrap_or(if prefer_start_edge { Alignment::Start } else { Alignment::Nearest });
        let to = match alignment {
            Alignment::Center => start - (viewport - (end - start)) / 2.0,
            Alignment::Start => start - padding,
            Alignment::End => end + padding - viewport,
            Alignment::Nearest => {
                let (start, end) = (start - padding, end + padding);
                if start >= position && end <= position + viewport {
                    return call(callback);
                }
                if start < position { start } else { end - viewport }
            }
        };
        mover.scroll_to(&node, to, Glide { animate, callback });
    }

    pub fn reveal_element(self, target: &HtmlElement, how: Reveal) {
        let Some((mover, container)) = self.mover() else { return call(how.callback) };
        let (rect, box_rect) = (target.get_bounding_client_rect(), container.get_bounding_client_rect());
        let delta = mover.orientation.pick(rect.left() - box_rect.left(), rect.top() - box_rect.top());
        let start = mover.position(&container) + delta;
        self.reveal_range(start, start + mover.orientation.offset_size(target), how);
    }

    pub fn page_backward(self, how: impl Into<Glide>) {
        self.page(-0.9, how.into());
    }

    pub fn page_forward(self, how: impl Into<Glide>) {
        self.page(0.9, how.into());
    }

    fn page(self, viewports: f64, how: Glide) {
        let Some((mover, node)) = self.mover() else { return call(how.callback) };
        let to = mover.position(&node) + viewports * mover.orientation.offset_size(&node);
        mover.scroll_to(&node, mover.clamp(&node, to), how);
    }

    pub fn jump_to_start_edge(self, how: impl Into<Glide>) {
        self.scroll_to(0.0, how);
    }

    pub fn jump_to_end_edge(self, how: impl Into<Glide>) {
        self.scroll_to(f64::INFINITY, how);
    }
}

impl ScrollerState {
    pub fn of(node: &HtmlElement) -> Self {
        Self {
            scroll_top: dom::scroll_top(node),
            scroll_height: f64::from(node.scroll_height()),
            offset_height: f64::from(node.offset_height()),
            scroll_left: dom::scroll_left(node),
            scroll_width: f64::from(node.scroll_width()),
            offset_width: f64::from(node.offset_width()),
        }
    }
}
