// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/TextareaSegmentManager.ts

use crate::core::wide::{Wide, WideBuf};
use std::borrow::Cow;
use std::rc::Rc;

named! {
    pub enum MentionSegmentType {
        User = "user",
        Role = "role",
        Channel = "channel",
        Navigation = "navigation",
        Emoji = "emoji",
        Special = "special",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionSegment {
    pub kind: MentionSegmentType,
    pub id: Rc<str>,
    pub display_text: Wide,
    pub actual_text: Wide,
    pub start: i32,
    pub end: i32,
}

impl MentionSegment {
    pub fn moved(&self, by: i32) -> MentionSegment {
        MentionSegment { start: self.start.saturating_add(by), end: self.end.saturating_add(by), ..self.clone() }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TextareaSegmentManager {
    segments: Vec<MentionSegment>,
}

impl TextareaSegmentManager {
    pub fn segments(&self) -> &[MentionSegment] {
        &self.segments
    }

    pub fn segments_copy(&self) -> Vec<MentionSegment> {
        self.segments.clone()
    }

    pub fn set_segments(&mut self, segments: Vec<MentionSegment>) {
        self.segments = segments;
    }

    pub fn clear(&mut self) {
        self.segments.clear();
    }

    pub fn display_to_actual(&self, display_text: &Wide) -> Wide {
        if self.segments.is_empty() {
            return display_text.clone();
        }
        let mut pieces = WideBuf::default();
        let mut cursor = 0;
        for segment in sorted_by_start(&self.segments).iter() {
            if segment.start > cursor {
                pieces.push(&display_text.slice(cursor, segment.start));
            }
            pieces.push(&segment.actual_text);
            cursor = segment.end;
        }
        if cursor < display_text.len() {
            pieces.push(&display_text.tail(cursor));
        }
        pieces.done()
    }

    pub fn update_segments_for_text_change(
        &mut self,
        change_start: i32,
        change_end: i32,
        replacement_length: i32,
    ) -> &[MentionSegment] {
        let length_delta = replacement_length.saturating_sub(change_end.saturating_sub(change_start));
        self.segments = std::mem::take(&mut self.segments)
            .into_iter()
            .filter_map(|segment| {
                if segment.end <= change_start {
                    Some(segment)
                } else {
                    (segment.start >= change_end).then(|| segment.moved(length_delta))
                }
            })
            .collect();
        &self.segments
    }

    /// Answers the new text; the new segments are `segments()`.
    pub fn insert_segment(
        &mut self,
        current_text: &Wide,
        insert_position: i32,
        display_text: &Wide,
        actual_text: &Wide,
        kind: MentionSegmentType,
        id: Rc<str>,
    ) -> Wide {
        let length = display_text.len();
        for segment in &mut self.segments {
            if segment.start >= insert_position {
                *segment = segment.moved(length);
            }
        }
        self.segments.push(MentionSegment {
            kind,
            id,
            display_text: display_text.clone(),
            actual_text: actual_text.clone(),
            start: insert_position,
            end: insert_position.saturating_add(length),
        });
        current_text.splice(insert_position, 0, display_text)
    }
}

fn sorted_by_start(segments: &[MentionSegment]) -> Cow<'_, [MentionSegment]> {
    if segments.is_sorted_by_key(|segment| segment.start) {
        return Cow::Borrowed(segments);
    }
    let mut sorted = segments.to_vec();
    sorted.sort_by_key(|segment| segment.start);
    Cow::Owned(sorted)
}
