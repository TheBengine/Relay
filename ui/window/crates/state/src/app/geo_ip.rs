// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/GeoIP.ts

#[derive(Default)]
pub struct GeoIpStore {}

rx::store!(pub fn geo_ip() -> GeoIpStore = GeoIpStore::default(););
