// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingDrafts.ts

use crate::messaging::composer_key::ComposerKey;
use base::Id;
pub use editor::composer::textarea_segment_manager::{MentionSegment, MentionSegmentType};
use editor::core::wide::Wide;
use rx::ObsMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::rc::Rc;

/// As the source writes one.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSegment {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    display_text: String,
    actual_text: String,
    start: i32,
    end: i32,
}

impl StoredSegment {
    fn of(segment: &MentionSegment) -> Self {
        Self {
            kind: segment.kind.as_str().into(),
            id: segment.id.to_string(),
            display_text: segment.display_text.text(),
            actual_text: segment.actual_text.text(),
            start: segment.start,
            end: segment.end,
        }
    }
    fn read(self) -> Option<MentionSegment> {
        Some(MentionSegment {
            kind: MentionSegmentType::parse(&self.kind)?,
            id: self.id.into(),
            display_text: self.display_text.into(),
            actual_text: self.actual_text.into(),
            start: self.start,
            end: self.end,
        })
    }
}

fn normalize_draft_segments(content: &str, segments: Option<&[MentionSegment]>) -> Vec<MentionSegment> {
    let Some(segments) = segments.filter(|segments| !segments.is_empty()) else { return Vec::new() };
    let content = Wide::from(content);
    let fits = |segment: &&MentionSegment| {
        segment.start >= 0
            && segment.end > segment.start
            && segment.end <= content.len()
            && content.slice(segment.start, segment.end) == segment.display_text
            && !segment.actual_text.is_empty()
    };
    let mut segments: Vec<_> = segments.iter().filter(fits).cloned().collect();
    segments.sort_by_key(|segment| segment.start);
    segments
}

pub fn segments_equal(a: &[MentionSegment], b: &[MentionSegment]) -> bool {
    a == b
}

#[derive(Default)]
pub struct MessagingDraftsStore {
    drafts: ObsMap<ComposerKey, base::Str>,
    draft_segments: ObsMap<ComposerKey, Rc<[MentionSegment]>>,
}

impl MessagingDraftsStore {
    pub fn create_draft(&self, channel_id: impl Into<ComposerKey>, content: &str, segments: Option<&[MentionSegment]>) {
        let channel_id = channel_id.into();
        if content.is_empty() {
            self.delete_draft(channel_id);
            return;
        }
        let segments = normalize_draft_segments(content, segments);
        rx::batch(|| {
            self.drafts.insert(channel_id.clone(), content.to_string().into());
            if segments.is_empty() {
                self.draft_segments.remove(&channel_id);
            } else {
                self.draft_segments.insert(channel_id, segments.into());
            }
        });
    }

    pub fn delete_draft(&self, channel_id: impl Into<ComposerKey>) {
        let channel_id = channel_id.into();
        rx::batch(|| {
            self.drafts.remove(&channel_id);
            self.draft_segments.remove(&channel_id);
        });
    }

    pub fn delete_channel_draft(&self, channel_id: Id) {
        self.delete_draft(channel_id);
    }

    pub fn get_draft(&self, channel_id: impl Into<ComposerKey>) -> base::Str {
        self.drafts.get(&channel_id.into()).unwrap_or_default()
    }

    pub fn get_draft_segments(&self, channel_id: impl Into<ComposerKey>) -> Rc<[MentionSegment]> {
        self.draft_segments.get(&channel_id.into()).unwrap_or_default()
    }

    pub fn get_all_drafts(&self) -> Vec<(ComposerKey, base::Str)> {
        self.drafts.with_all(|all| all.iter().map(|(key, text)| (key.clone(), text.clone())).collect())
    }

    fn write_drafts(&self) -> Option<String> {
        serde_json::to_string(&self.get_all_drafts().into_iter().collect::<BTreeMap<_, _>>()).ok()
    }

    fn read_drafts(&self, json: &str) -> serde_json::Result<()> {
        self.drafts.replace(serde_json::from_str::<BTreeMap<ComposerKey, base::Str>>(json)?);
        Ok(())
    }

    fn write_segments(&self) -> Option<String> {
        let all: BTreeMap<_, Vec<_>> = self
            .draft_segments
            .with_all(|all| all.iter().map(|(key, segments)| (key.clone(), segments.iter().map(StoredSegment::of).collect())).collect());
        serde_json::to_string(&all).ok()
    }

    fn read_segments(&self, json: &str) -> serde_json::Result<()> {
        let all: BTreeMap<ComposerKey, Vec<StoredSegment>> = serde_json::from_str(json)?;
        self.draft_segments.replace(all.into_iter().map(|(key, segments)| (key, segments.into_iter().filter_map(StoredSegment::read).collect())));
        Ok(())
    }
}

rx::store!(pub fn messaging_drafts() -> MessagingDraftsStore = MessagingDraftsStore::default(););

pub fn start() {
    let store = messaging_drafts();
    host::storage::persist("Drafts")
        .custom("drafts", || store.write_drafts(), |json| store.read_drafts(json), || store.drafts.clear())
        .custom("draftSegments", || store.write_segments(), |json| store.read_segments(json), || store.draft_segments.clear())
        .start();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(text: &str, start: i32, end: i32) -> MentionSegment {
        MentionSegment { kind: MentionSegmentType::User, id: "5".into(), display_text: text.into(), actual_text: "<@5>".into(), start, end }
    }

    #[test]
    fn mentions_stay_only_where_their_text_stands() {
        let drafts = MessagingDraftsStore::default();
        // The emoji counts two units.
        drafts.create_draft(Id(1), "😀 @bo @al", Some(&[segment("@al", 7, 10), segment("@bo", 3, 6), segment("@bo", 2, 5), segment("@al", 9, 12)]));
        let starts = |drafts: &MessagingDraftsStore| drafts.get_draft_segments(Id(1)).iter().map(|segment| segment.start).collect::<Vec<_>>();
        assert_eq!(starts(&drafts), [3, 7]);
        let (texts, segments) = (drafts.write_drafts().unwrap(), drafts.write_segments().unwrap());
        assert_eq!(texts, r#"{"1":"😀 @bo @al"}"#);
        assert!(segments.starts_with(r#"{"1":[{"type":"user","id":"5","displayText":"@bo","actualText":"<@5>","start":3,"end":6}"#), "{segments}");
        let again = MessagingDraftsStore::default();
        again.read_drafts(&texts).unwrap();
        again.read_segments(&segments).unwrap();
        assert_eq!((again.get_draft(Id(1)), starts(&again)), ("😀 @bo @al".into(), vec![3, 7]));
        drafts.create_draft(Id(1), "", None);
        assert!(drafts.get_all_drafts().is_empty() && drafts.get_draft_segments(Id(1)).is_empty());
    }
}
