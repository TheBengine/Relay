// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/DiscoveryFeatures.ts

use super::runtime_config_snapshot::{InstanceCommunity, InstanceFeatures};

pub fn discovery_enabled_of(features: &InstanceFeatures) -> bool {
    features.discovery_enabled != Some(false)
}

pub fn is_discovery_available(features: &InstanceFeatures, community: &InstanceCommunity) -> bool {
    !community.single_community && discovery_enabled_of(features)
}
