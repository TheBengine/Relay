// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/MediaPermission.ts

#[derive(Default)]
pub struct MediaPermissionStore {}

rx::store!(pub fn media_permission() -> MediaPermissionStore = MediaPermissionStore::default(););
