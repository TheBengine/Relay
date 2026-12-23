// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ScrollIndicatorStateMachine.ts

use super::floating_unread_edges::VerticalEdge;
use view::Str;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ScrollIndicatorSeverity {
    Unread,
    Mention,
}
impl ScrollIndicatorSeverity {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "mention" => Some(Self::Mention),
            "unread" => Some(Self::Unread),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Mention => "mention",
            Self::Unread => "unread",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ScrollIndicatorTargetMeasurement {
    pub id: Str,
    pub severity: ScrollIndicatorSeverity,
    pub top: f64,
    pub bottom: f64,
    pub order: usize,
}

#[derive(Clone, Debug)]
pub struct ActiveScrollIndicator {
    pub direction: VerticalEdge,
    pub target: ScrollIndicatorTargetMeasurement,
    distance: f64,
}
/// The same indicator, wherever it was measured.
impl PartialEq for ActiveScrollIndicator {
    fn eq(&self, other: &Self) -> bool {
        self.target.id == other.target.id && self.target.severity == other.target.severity
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ActiveScrollIndicators {
    pub top: Option<ActiveScrollIndicator>,
    pub bottom: Option<ActiveScrollIndicator>,
}

const VISIBILITY_EPSILON: f64 = 0.5;

fn is_finite_measurement(target: &ScrollIndicatorTargetMeasurement) -> bool {
    target.top.is_finite() && target.bottom.is_finite() && target.bottom >= target.top
}

fn is_better(candidate: &ActiveScrollIndicator, current: &Option<ActiveScrollIndicator>) -> bool {
    let Some(current) = current else { return true };
    if candidate.target.severity != current.target.severity {
        return candidate.target.severity > current.target.severity;
    }
    if candidate.distance != current.distance {
        return candidate.distance < current.distance;
    }
    candidate.target.order < current.target.order
}

pub fn resolve_active_scroll_indicators(
    scroll_top: f64,
    viewport_height: f64,
    targets: &[ScrollIndicatorTargetMeasurement],
) -> ActiveScrollIndicators {
    let viewport_top = scroll_top.max(0.0);
    let viewport_bottom = viewport_top + viewport_height.max(0.0);
    let mut active = ActiveScrollIndicators::default();
    for target in targets.iter().filter(|target| !target.id.is_empty() && is_finite_measurement(target)) {
        let (direction, distance, place) = if target.bottom <= viewport_top + VISIBILITY_EPSILON {
            (VerticalEdge::Top, viewport_top - target.bottom, &mut active.top)
        } else if target.top >= viewport_bottom - VISIBILITY_EPSILON {
            (VerticalEdge::Bottom, target.top - viewport_bottom, &mut active.bottom)
        } else {
            continue;
        };
        let candidate = ActiveScrollIndicator { direction, target: target.clone(), distance: distance.max(0.0) };
        if is_better(&candidate, place) {
            *place = Some(candidate);
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::ScrollIndicatorSeverity::{Mention, Unread};
    use super::*;

    fn at(id: &'static str, severity: ScrollIndicatorSeverity, top: f64, order: usize) -> ScrollIndicatorTargetMeasurement {
        ScrollIndicatorTargetMeasurement { id: id.into(), severity, top, bottom: top + 10.0, order }
    }

    #[test]
    fn nearest_first_and_mentions_before_unread() {
        let targets = [at("a", Unread, 0.0, 0), at("b", Unread, 20.0, 1), at("c", Unread, 60.0, 2), at("d", Mention, 200.0, 3), at("e", Unread, 160.0, 4)];
        let active = resolve_active_scroll_indicators(50.0, 100.0, &targets);
        assert_eq!(active.top.unwrap().target.id, "b");
        assert_eq!(active.bottom.unwrap().target.id, "d");
        assert_eq!(resolve_active_scroll_indicators(0.0, 300.0, &targets), ActiveScrollIndicators::default());
    }
}
