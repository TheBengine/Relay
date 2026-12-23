// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/HostedMedia.ts

use super::network_origin::OFFICIAL_HOSTED_MEDIA_BASE_URL;
use base::Str;

pub fn hosted_image_url(name: &str) -> Str {
    format!("{OFFICIAL_HOSTED_MEDIA_BASE_URL}/{name}").into()
}
