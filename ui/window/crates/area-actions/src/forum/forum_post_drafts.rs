// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/state/ForumPostDrafts.ts

use base::{Id, Str};
use rx::ObsMap;

#[derive(Clone, Default, PartialEq)]
pub struct ForumPostDraft {
    pub title: Str,
    pub tags: Vec<Id>,
}

/// The posts that are being written, one in a forum. The text is in the ordinary drafts.
#[derive(Default)]
pub struct ForumPostDraftsStore {
    drafts: ObsMap<Id, ForumPostDraft>,
}

impl ForumPostDraftsStore {
    pub fn get(&self, forum_id: Id) -> Option<ForumPostDraft> {
        self.drafts.get(&forum_id)
    }
    pub fn open(&self, forum_id: Id, title: Str) {
        self.drafts.insert(forum_id, ForumPostDraft { title, tags: Vec::new() });
    }
    pub fn update(&self, forum_id: Id, change: impl FnOnce(&mut ForumPostDraft)) {
        if let Some(mut draft) = rx::untracked(|| self.get(forum_id)) {
            change(&mut draft);
            self.drafts.insert(forum_id, draft);
        }
    }
    pub fn close(&self, forum_id: Id) {
        self.drafts.remove(&forum_id);
    }
    pub fn reset(&self) {
        self.drafts.clear();
    }
}

rx::store!(pub fn forum_post_drafts() -> ForumPostDraftsStore = ForumPostDraftsStore::default(););

pub fn start() {
    state::app::resettable_states::register("ForumPostDrafts", || forum_post_drafts().reset());
}
