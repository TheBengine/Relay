// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/PlaceholderSpecs.ts and SkeletonSeed.ts

//! The shape of the grey messages that stand for those not loaded: the same for a channel each time. Of
//! SkeletonLayoutMemory.ts there is only the height of the last column shown, until the window is closed.

use base::Id;
use std::cell::Cell;
use std::rc::Rc;
use ui_base::theme::rem_from_px::rem_scale;
use view::prelude::*;

const FILLER_WRAPPER_VERTICAL_PADDING: f64 = 28.0;
const MESSAGE_LINE_HEIGHT: f64 = 22.0;
const MESSAGE_ROW_VERTICAL_PADDING: f64 = 4.0;
const MESSAGE_HEIGHT_COMPACT: f64 = MESSAGE_LINE_HEIGHT + MESSAGE_ROW_VERTICAL_PADDING;
const COZY_LEAD_MESSAGE_HEIGHT: f64 = MESSAGE_LINE_HEIGHT * 2.0 + MESSAGE_ROW_VERTICAL_PADDING;
const COZY_GROUPED_MESSAGE_HEIGHT: f64 = MESSAGE_LINE_HEIGHT + MESSAGE_ROW_VERTICAL_PADDING;
const ATTACHMENT_MARGIN: f64 = 8.0;
const ATTACHMENT_WIDTH: (f64, f64) = (140.0, 400.0);
const ATTACHMENT_HEIGHT: (f64, f64) = (100.0, 320.0);
const USERNAME_WIDTH: (f64, f64) = (48.0, 36.0);
const TIMESTAMP_WIDTH: (f64, f64) = (8.0, 12.0);
const LINE_WIDTH: (f64, f64) = (75.0, 18.0);
const MIN_MESSAGE_GROUPS: f64 = 10.0;
const MAX_MESSAGE_GROUPS: f64 = 30.0;
const GROUP_LINE_RANGE: f64 = 4.0;
const ATTACHMENT_GROUPS: f64 = 8.0;
const GROUP_COUNT_OVERSHOOT: f64 = 1.05;
const COZY_GROUP_COUNT_FACTOR: f64 = 0.87;
const MIN_ESTIMATED_VIEWPORT_HEIGHT: f64 = 400.0;
const MEAN_GROUP_LINE_COUNT: f64 = (1.0 + GROUP_LINE_RANGE) / 2.0;
const MAX_MEASURED_HEIGHT: f64 = 8192.0;

thread_local! {
    static REMEMBERED_VIEWPORT_HEIGHT: Cell<Option<f64>> = const { Cell::new(None) };
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderMessageGroup {
    /// In percent, like the other widths.
    pub line_widths: Vec<f64>,
    pub username_width: f64,
    pub timestamp_width: f64,
    /// Width and height in pixels.
    pub attachment: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderSpecs {
    pub compact: bool,
    pub compact_avatars_visible: bool,
    pub groups: Rc<Vec<PlaceholderMessageGroup>>,
    pub total_height: f64,
    pub group_spacing: f64,
}

/// `createSkeletonRandomFromKey`: the same numbers for the same text.
fn random_from_key(key: &str) -> impl FnMut() -> f64 {
    let hash = |hash: u32, unit: u16| (hash ^ u32::from(unit)).wrapping_mul(16_777_619);
    let seed = key.encode_utf16().fold(2_166_136_261, hash);
    let mut state = if seed == 0 { 0x9e37_79b9 } else { seed };
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / 4_294_967_296.0
    }
}

fn message_groups(compact: bool, viewport_height: f64) -> f64 {
    let average = if compact {
        MESSAGE_HEIGHT_COMPACT * MEAN_GROUP_LINE_COUNT
    } else {
        COZY_LEAD_MESSAGE_HEIGHT + COZY_GROUPED_MESSAGE_HEIGHT * (MEAN_GROUP_LINE_COUNT - 1.0)
    };
    let rows = (viewport_height.max(MIN_ESTIMATED_VIEWPORT_HEIGHT) / average).ceil();
    let clamped = (GROUP_COUNT_OVERSHOOT * rows).ceil().clamp(MIN_MESSAGE_GROUPS, MAX_MESSAGE_GROUPS);
    if compact { clamped } else { (COZY_GROUP_COUNT_FACTOR * clamped).round() }
}

fn generate(compact: bool, compact_avatars_visible: bool, group_spacing: f64, count: f64, seed: &str) -> PlaceholderSpecs {
    let density = if compact { '1' } else { '0' };
    let mut random = random_from_key(&format!("{seed}|{density}|{group_spacing}"));
    let mut total_height = FILLER_WRAPPER_VERTICAL_PADDING;
    let mut groups = Vec::new();
    for index in 0..count as usize {
        let line_count = (random() * GROUP_LINE_RANGE).floor() + 1.0;
        let line_widths = (0..line_count as usize).map(|_| LINE_WIDTH.0 + random() * LINE_WIDTH.1).collect();
        groups.push(PlaceholderMessageGroup {
            line_widths,
            username_width: USERNAME_WIDTH.0 + random() * USERNAME_WIDTH.1,
            timestamp_width: TIMESTAMP_WIDTH.0 + random() * TIMESTAMP_WIDTH.1,
            attachment: None,
        });
        if index > 0 {
            total_height += group_spacing;
        }
        total_height += if compact {
            MESSAGE_HEIGHT_COMPACT * line_count
        } else {
            COZY_LEAD_MESSAGE_HEIGHT + COZY_GROUPED_MESSAGE_HEIGHT * (line_count - 1.0)
        };
    }
    let attachments = ((count / MAX_MESSAGE_GROUPS) * ATTACHMENT_GROUPS).round().max(1.0).min(count);
    let mut free: Vec<usize> = (0..groups.len()).collect();
    for _ in 0..attachments as usize {
        if free.is_empty() {
            break;
        }
        let at = (random() * free.len() as f64) as usize;
        let group = free.remove(at.min(free.len() - 1));
        let mut between = |(min, max): (f64, f64)| (random() * (max - min + 1.0)).floor() + min;
        let size = (between(ATTACHMENT_WIDTH), between(ATTACHMENT_HEIGHT));
        if let Some(group) = groups.get_mut(group) {
            group.attachment = Some(size);
        }
        total_height += size.1 + ATTACHMENT_MARGIN;
    }
    PlaceholderSpecs { compact, compact_avatars_visible, groups: Rc::new(groups), total_height, group_spacing }
}

/// `reportSkeletonMessagePresentation`, for the height alone.
pub fn remember_viewport_height(element: Option<&HtmlElement>) {
    let height = element.map_or(0.0, |element| element.get_bounding_client_rect().height());
    let height = (height / rem_scale(&dom::document())).round();
    REMEMBERED_VIEWPORT_HEIGHT.set(Some(height.clamp(0.0, MAX_MEASURED_HEIGHT)));
}

fn default_viewport_height() -> f64 {
    let height = dom::window().inner_height().ok().and_then(|height| height.as_f64()).unwrap_or(0.0);
    (height / rem_scale(&dom::document())).round().clamp(0.0, MAX_MEASURED_HEIGHT)
}

pub fn use_message_list_placeholder_specs(
    channel_id: Id,
    compact: bool,
    compact_avatars_visible: bool,
    group_spacing: f64,
) -> PlaceholderSpecs {
    let viewport_height = use_ref(|| REMEMBERED_VIEWPORT_HEIGHT.get().unwrap_or_else(default_viewport_height)).get();
    let count = message_groups(compact, viewport_height);
    use_memo((compact, compact_avatars_visible, group_spacing, count, channel_id), move || {
        generate(compact, compact_avatars_visible, group_spacing, count, &channel_id.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_in_the_original() {
        // node: createSkeletonRandomFromKey('1|0|16')
        let mut random = random_from_key("1|0|16");
        let first = random();
        assert!((0.0..1.0).contains(&first) && first != random());
        assert_eq!(message_groups(false, 800.0), 10.0);
        assert_eq!(message_groups(true, 800.0), 14.0);
    }
}
