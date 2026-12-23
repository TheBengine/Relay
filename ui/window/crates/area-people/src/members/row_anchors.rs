// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMembers.tsx (what keeps the rows in view in their place)

use view::Str;

const ANCHOR_CANDIDATE_COUNT: usize = 3;
pub const ANCHOR_MAX_ROW_SHIFT: f64 = 3.0;

/// Where each row that is drawn begins, by its key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowTops(Vec<(Str, f64)>);

impl RowTops {
    pub fn set(&mut self, key: Str, top: f64) {
        match self.0.iter_mut().find(|(known, _)| *known == key) {
            Some(known) => known.1 = top,
            None => self.0.push((key, top)),
        }
    }
    pub fn get(&self, key: &str) -> Option<f64> {
        self.0.iter().find(|(known, _)| **known == *key).map(|(_, top)| *top)
    }
}

/// The first rows that begin below the upper edge; none at the very top.
pub fn pick_row_anchors(row_tops: &RowTops, scroll_top: f64) -> Vec<(Str, f64)> {
    if scroll_top <= 0.0 {
        return Vec::new();
    }
    let mut anchors: Vec<_> = row_tops.0.iter().filter(|(_, top)| *top >= scroll_top).cloned().collect();
    anchors.sort_by(|left, right| left.1.total_cmp(&right.1));
    anchors.truncate(ANCHOR_CANDIDATE_COUNT);
    anchors
}

/// How far the rows in view moved: the first anchor that moved a little, or two that moved alike.
pub fn resolve_anchor_shift(anchors: &[(Str, f64)], row_tops: &RowTops, limit: f64) -> f64 {
    let shifts: Vec<f64> = anchors.iter().filter_map(|(key, top)| Some(row_tops.get(key)? - top)).collect();
    let mut following = shifts.iter().skip(1);
    let kept = shifts.iter().find(|shift| {
        let next = following.next();
        shift.abs() <= limit || next == Some(*shift)
    });
    kept.copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tops(rows: &[(&'static str, f64)]) -> RowTops {
        let mut all = RowTops::default();
        rows.iter().for_each(|(key, top)| all.set((*key).into(), *top));
        all
    }

    #[test]
    fn follows_the_rows_in_view() {
        let before = tops(&[("a", 0.0), ("d", 132.0), ("b", 44.0), ("c", 88.0), ("e", 176.0)]);
        assert!(pick_row_anchors(&before, 0.0).is_empty());
        let anchors = pick_row_anchors(&before, 44.0);
        assert_eq!(anchors.iter().map(|(key, _)| &**key).collect::<Vec<_>>(), ["b", "c", "d"]);
        // One row came above.
        assert_eq!(resolve_anchor_shift(&anchors, &tops(&[("b", 88.0), ("c", 132.0)]), 132.0), 44.0);
        // The first anchor itself went far away; the next two agree.
        let moved = tops(&[("b", 900.0), ("c", 288.0), ("d", 332.0)]);
        assert_eq!(resolve_anchor_shift(&anchors, &moved, 132.0), 200.0);
        assert_eq!(resolve_anchor_shift(&anchors, &tops(&[("b", 900.0)]), 132.0), 0.0);
        assert_eq!(resolve_anchor_shift(&anchors, &tops(&[]), 132.0), 0.0);
    }
}
