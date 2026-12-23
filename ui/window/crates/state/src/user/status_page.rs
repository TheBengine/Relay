// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/StatusPage.ts

#[derive(Default)]
pub struct StatusPageStore {}

rx::store!(pub fn status_page() -> StatusPageStore = StatusPageStore::default(););
