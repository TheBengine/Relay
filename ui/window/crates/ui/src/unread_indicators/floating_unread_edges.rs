// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FloatingUnreadEdges.ts

use super::scroll_indicator_state_machine::ScrollIndicatorSeverity;
use rustc_hash::FxHashMap;
use std::cmp::Ordering;
use view::Str;

/// `VerticalEdge` of `features/ui/AxisOrientation.ts`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerticalEdge {
    Top,
    Bottom,
}
impl VerticalEdge {
    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FloatingUnreadTarget {
    pub id: Str,
    pub severity: ScrollIndicatorSeverity,
}

/// Within the scrolled content.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct FloatingUnreadTargetBounds {
    pub top: f64,
    pub bottom: f64,
}

#[derive(Clone, Debug)]
pub struct MeasuredFloatingUnreadTarget {
    pub target: FloatingUnreadTarget,
    pub bounds: FloatingUnreadTargetBounds,
}
/// The same target, wherever it was measured.
impl PartialEq for MeasuredFloatingUnreadTarget {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct FloatingUnreadEdges {
    pub top: Option<MeasuredFloatingUnreadTarget>,
    pub bottom: Option<MeasuredFloatingUnreadTarget>,
}

/// Prepared so that every scroll step only looks up two places.
#[derive(Clone, Debug, Default)]
pub struct FloatingUnreadTargetIndex {
    by_bottom: Vec<MeasuredFloatingUnreadTarget>,
    /// For each place in `by_bottom`: which of those up to it to show.
    top_candidates: Vec<usize>,
    by_top: Vec<MeasuredFloatingUnreadTarget>,
    /// For each place in `by_top`: which of those from it on to show.
    bottom_candidates: Vec<usize>,
}

const VISIBILITY_EPSILON: f64 = 0.5;

fn compare(a: [f64; 2], b: [f64; 2], ids: (&Str, &Str)) -> Ordering {
    let number = |n: usize| a[n].partial_cmp(&b[n]).unwrap_or(Ordering::Equal);
    number(0).then_with(|| number(1)).then_with(|| ids.0.cmp(ids.1))
}

impl FloatingUnreadTargetIndex {
    pub fn from_measurements(targets: Vec<MeasuredFloatingUnreadTarget>) -> Self {
        let mut by_bottom = targets.clone();
        by_bottom.sort_by(|a, b| {
            compare([a.bounds.bottom, a.bounds.top], [b.bounds.bottom, b.bounds.top], (&a.target.id, &b.target.id))
        });
        let mut by_top = targets;
        by_top.sort_by(|a, b| {
            compare([a.bounds.top, a.bounds.bottom], [b.bounds.top, b.bounds.bottom], (&a.target.id, &b.target.id))
        });
        let is_mention = |list: &[MeasuredFloatingUnreadTarget], n: usize| {
            list[n].target.severity == ScrollIndicatorSeverity::Mention
        };
        // The first one, or the first mention once there is one.
        let mut chosen = None::<usize>;
        let top_candidates = (0..by_bottom.len())
            .map(|next| match chosen {
                Some(current) if is_mention(&by_bottom, current) || !is_mention(&by_bottom, next) => current,
                _ => *chosen.insert(next),
            })
            .collect();
        // The last one, or the last mention once there is one.
        let mut chosen = None::<usize>;
        let mut bottom_candidates = vec![0; by_top.len()];
        for current in (0..by_top.len()).rev() {
            bottom_candidates[current] = match chosen {
                Some(next) if is_mention(&by_top, next) || !is_mention(&by_top, current) => next,
                _ => *chosen.insert(current),
            };
        }
        Self { by_bottom, top_candidates, by_top, bottom_candidates }
    }

    pub fn from_bounds(targets: &[FloatingUnreadTarget], bounds: &FxHashMap<Str, FloatingUnreadTargetBounds>) -> Self {
        let measured = targets.iter().filter_map(|target| {
            let bounds = *bounds.get(&target.id)?;
            Some(MeasuredFloatingUnreadTarget { target: target.clone(), bounds })
        });
        Self::from_measurements(measured.collect())
    }

    pub fn select_edges(&self, scroll_top: f64, viewport_height: f64) -> FloatingUnreadEdges {
        let viewport_top = scroll_top.max(0.0);
        let viewport_bottom = viewport_top + viewport_height.max(0.0);
        let above = self.by_bottom.partition_point(|target| target.bounds.bottom <= viewport_top + VISIBILITY_EPSILON);
        let below = self.by_top.partition_point(|target| target.bounds.top < viewport_bottom - VISIBILITY_EPSILON);
        FloatingUnreadEdges {
            top: above.checked_sub(1).map(|last| self.by_bottom[self.top_candidates[last]].clone()),
            bottom: self.bottom_candidates.get(below).map(|chosen| self.by_top[*chosen].clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ScrollIndicatorSeverity::{Mention, Unread};
    use super::*;

    fn index(list: &[(&'static str, ScrollIndicatorSeverity, f64)]) -> FloatingUnreadTargetIndex {
        let measured = list.iter().map(|(id, severity, top)| MeasuredFloatingUnreadTarget {
            target: FloatingUnreadTarget { id: (*id).into(), severity: *severity },
            bounds: FloatingUnreadTargetBounds { top: *top, bottom: *top + 10.0 },
        });
        FloatingUnreadTargetIndex::from_measurements(measured.collect())
    }
    fn shown(edges: FloatingUnreadEdges) -> (Option<String>, Option<String>) {
        let id = |edge: Option<MeasuredFloatingUnreadTarget>| edge.map(|edge| edge.target.id.to_string());
        (id(edges.top), id(edges.bottom))
    }
    fn both(top: &str, bottom: &str) -> (Option<String>, Option<String>) {
        (Some(top.into()), Some(bottom.into()))
    }

    #[test]
    fn farthest_of_the_same_kind_as_in_the_source() {
        let index = index(&[("b", Unread, 20.0), ("a", Unread, 0.0), ("c", Unread, 60.0), ("e", Unread, 200.0), ("d", Unread, 160.0)]);
        assert_eq!(shown(index.select_edges(50.0, 100.0)), both("a", "e"));
        assert_eq!(shown(index.select_edges(0.0, 300.0)), (None, None));
        assert_eq!(shown(index.select_edges(-5.0, 100.0)), (None, Some("e".into())));
    }

    #[test]
    fn mentions_win() {
        let index = index(&[("a", Unread, 0.0), ("b", Mention, 20.0), ("c", Mention, 200.0), ("d", Unread, 220.0)]);
        assert_eq!(shown(index.select_edges(50.0, 100.0)), both("b", "c"));
        assert_eq!(shown(index.select_edges(15.0, 100.0)), both("a", "c"));
        assert_eq!(shown(index.select_edges(15.0, 190.0)), both("a", "d"));
    }
}
