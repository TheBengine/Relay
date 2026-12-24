// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/stepped_carousel/SteppedCarouselStateMachine.ts

use view::Str;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Height {
    Auto,
    Px(i32),
}

/// What the carousel is given.
#[derive(Clone, PartialEq, Debug)]
pub struct Given {
    pub step: Str,
    pub steps: Vec<Str>,
    pub direction: Option<i32>,
    pub focus_on_step_change: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Snapshot {
    pub step: Str,
    steps: Vec<Str>,
    pub direction: i32,
    pub content_height: Height,
    focus_on_step_change: bool,
    /// Goes up each time the focus should move into the step.
    pub focus_request_id: u32,
}

pub enum Event {
    PropsChanged(Given),
    Measured { offset_height: i32, scroll_height: i32 },
}

/// Above 0 when the next step comes later in the row.
fn resolve_direction(steps: &[Str], previous: &Str, next: &Str) -> i32 {
    let place = |step: &Str| steps.iter().position(|known| known == step).map(|place| place as i32);
    match (place(previous), place(next)) {
        (Some(previous), Some(next)) => next - previous,
        _ => 0,
    }
}

pub fn resolve_height(offset_height: i32, scroll_height: i32) -> Height {
    match offset_height.max(scroll_height) {
        measured if measured > 0 => Height::Px(measured),
        _ => Height::Auto,
    }
}

impl Snapshot {
    pub fn new(given: Given) -> Self {
        let Given { step, steps, direction, focus_on_step_change } = given;
        let direction = direction.unwrap_or(0);
        Self { step, steps, direction, content_height: Height::Auto, focus_on_step_change, focus_request_id: 0 }
    }

    pub fn differs_from(&self, given: &Given) -> bool {
        self.step != given.step
            || self.focus_on_step_change != given.focus_on_step_change
            || given.direction.is_some_and(|direction| direction != self.direction)
            || self.steps != given.steps
    }

    pub fn after(&self, event: Event) -> Self {
        match event {
            Event::PropsChanged(given) => {
                let Given { step, steps, direction, focus_on_step_change } = given;
                let moved = step != self.step;
                let focus = focus_on_step_change && (moved || !self.focus_on_step_change);
                let own = || if moved { resolve_direction(&steps, &self.step, &step) } else { self.direction };
                Self {
                    direction: direction.unwrap_or_else(own),
                    step,
                    steps,
                    content_height: self.content_height,
                    focus_on_step_change,
                    focus_request_id: self.focus_request_id + u32::from(focus),
                }
            }
            Event::Measured { offset_height, scroll_height } => {
                Self { content_height: resolve_height(offset_height, scroll_height), ..self.clone() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(step: &'static str, direction: Option<i32>, focus_on_step_change: bool) -> Given {
        Given { step: step.into(), steps: ["a", "b", "c"].map(Str::from).to_vec(), direction, focus_on_step_change }
    }

    #[test]
    fn directions_and_focus() {
        let first = Snapshot::new(given("a", None, false));
        assert!(!first.differs_from(&given("a", None, false)));
        let third = first.after(Event::PropsChanged(given("c", None, true)));
        assert_eq!((third.direction, third.focus_request_id), (2, 1));
        let same = third.after(Event::PropsChanged(given("c", None, true)));
        assert_eq!((same.direction, same.focus_request_id), (2, 1));
        let second = same.after(Event::PropsChanged(given("b", None, true)));
        assert_eq!((second.direction, second.focus_request_id), (-1, 2));
        let unknown = second.after(Event::PropsChanged(given("x", None, false)));
        assert_eq!((unknown.direction, unknown.focus_request_id), (0, 2));
        assert_eq!(unknown.after(Event::PropsChanged(given("a", Some(7), false))).direction, 7);
    }

    #[test]
    fn heights() {
        let first = Snapshot::new(given("a", None, false));
        let measured = first.after(Event::Measured { offset_height: 40, scroll_height: 52 });
        assert_eq!(measured.content_height, Height::Px(52));
        assert_eq!(measured.after(Event::Measured { offset_height: 0, scroll_height: 0 }).content_height, Height::Auto);
    }
}
