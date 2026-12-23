// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadGuilds.ts

#[derive(Default)]
pub struct ThreadGuildsStore {}

rx::store!(pub fn thread_guilds() -> ThreadGuildsStore = ThreadGuildsStore::default(););
