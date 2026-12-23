// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadPanel.ts

#[derive(Default)]
pub struct ThreadPanelStore {}

rx::store!(pub fn thread_panel() -> ThreadPanelStore = ThreadPanelStore::default(););
