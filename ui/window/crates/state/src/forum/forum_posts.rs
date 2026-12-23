// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/state/ForumPosts.ts

#[derive(Default)]
pub struct ForumPostsStore {}

rx::store!(pub fn forum_posts() -> ForumPostsStore = ForumPostsStore::default(););
