// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/AccountIdentityFeatures.ts

use super::runtime_config_snapshot::InstanceFeatures;
use base::constants::account_identity_constants::{account_identity_modes, tag_styles};
use base::Str;

pub fn account_identity_of(features: &InstanceFeatures) -> Str {
    features.account_identity.clone().unwrap_or(Str::Static(account_identity_modes::EMAIL))
}

pub fn uses_username_sign_in(features: &InstanceFeatures) -> bool {
    account_identity_of(features) == account_identity_modes::USERNAME
}

pub fn tag_style_of(features: &InstanceFeatures) -> Str {
    if uses_username_sign_in(features) {
        return Str::Static(tag_styles::NONE);
    }
    features.tag_style.clone().unwrap_or(Str::Static(tag_styles::RANDOM))
}

pub fn uses_unique_usernames(features: &InstanceFeatures) -> bool {
    tag_style_of(features) == tag_styles::NONE
}
