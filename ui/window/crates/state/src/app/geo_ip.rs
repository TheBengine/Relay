// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/GeoIP.ts

use base::Str;

/// Where the person is, which only Fluxer's own service tells, for its age rules. Nothing is asked; the answer is "not known".
#[derive(Default)]
pub struct GeoIpStore {}

impl GeoIpStore {
    pub fn country_code(&self) -> Option<Str> {
        None
    }
    pub fn region_code(&self) -> Option<Str> {
        None
    }
}

rx::store!(pub fn geo_ip() -> GeoIpStore = GeoIpStore::default(););
