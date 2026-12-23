// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/state/ForumReadState.ts

#[derive(Default)]
pub struct ForumReadStateStore {}

rx::store!(pub fn forum_read_state() -> ForumReadStateStore = ForumReadStateStore::default(););
