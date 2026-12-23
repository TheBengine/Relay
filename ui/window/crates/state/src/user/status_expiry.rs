// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/StatusExpiry.ts

#[derive(Default)]
pub struct StatusExpiryStore {}

rx::store!(pub fn status_expiry() -> StatusExpiryStore = StatusExpiryStore::default(););
