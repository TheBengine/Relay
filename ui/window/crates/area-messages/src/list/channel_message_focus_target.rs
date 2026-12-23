// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessageFocusTarget.ts

use base::Id;

const MIN_VISIBLE_RATIO_FOR_FOCUS: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MessageFocusCandidate {
    pub message_id: Id,
    pub top: f64,
    pub bottom: f64,
    pub height: f64,
}

impl MessageFocusCandidate {
    fn visible_height(&self, viewport_top: f64, viewport_bottom: f64) -> f64 {
        (self.bottom.min(viewport_bottom) - self.top.max(viewport_top)).max(0.0)
    }
}

/// The lowest message of which three quarters are shown, or else the one most is shown of.
pub fn resolve_bottommost_focusable_message_id(candidates: &[MessageFocusCandidate], viewport_top: f64, viewport_bottom: f64) -> Option<Id> {
    let mut bottommost: Option<(f64, Id)> = None;
    let mut most: Option<(f64, f64, Id)> = None;
    for candidate in candidates.iter().filter(|candidate| candidate.height != 0.0) {
        let visible = candidate.visible_height(viewport_top, viewport_bottom);
        let is_more = most.is_none_or(|(height, bottom, _)| visible > height || (visible == height && candidate.bottom > bottom));
        if visible > 0.0 && is_more {
            most = Some((visible, candidate.bottom, candidate.message_id));
        }
        if visible / candidate.height < MIN_VISIBLE_RATIO_FOR_FOCUS {
            continue;
        }
        if bottommost.is_none_or(|(bottom, _)| candidate.bottom > bottom) {
            bottommost = Some((candidate.bottom, candidate.message_id));
        }
    }
    let found = bottommost.map(|(_, id)| id).or(most.map(|(_, _, id)| id));
    found.or_else(|| candidates.last().map(|candidate| candidate.message_id))
}

pub fn resolve_topmost_focusable_message_id(candidates: &[MessageFocusCandidate], viewport_top: f64, viewport_bottom: f64) -> Option<Id> {
    let is_shown = |candidate: &&MessageFocusCandidate| {
        candidate.height != 0.0
            && candidate.visible_height(viewport_top, viewport_bottom) / candidate.height >= MIN_VISIBLE_RATIO_FOR_FOCUS
    };
    let topmost = candidates.iter().find(is_shown).map(|candidate| candidate.message_id);
    topmost.or_else(|| resolve_bottommost_focusable_message_id(candidates, viewport_top, viewport_bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_what_is_shown() {
        let at = |id, top: f64, height: f64| MessageFocusCandidate { message_id: Id(id), top, bottom: top + height, height };
        let all = [at(1, -30.0, 40.0), at(2, 10.0, 40.0), at(3, 50.0, 0.0), at(4, 50.0, 100.0)];
        assert_eq!(resolve_bottommost_focusable_message_id(&all, 0.0, 100.0), Some(Id(2)));
        assert_eq!(resolve_topmost_focusable_message_id(&all, 0.0, 100.0), Some(Id(2)));
        assert_eq!(resolve_bottommost_focusable_message_id(&all, 60.0, 80.0), Some(Id(4)));
        assert_eq!(resolve_bottommost_focusable_message_id(&all, 500.0, 600.0), Some(Id(4)));
        assert_eq!(resolve_bottommost_focusable_message_id(&[], 0.0, 1.0), None);
    }
}
