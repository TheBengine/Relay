// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/GlobalLimits.ts

use super::limit_resolver_adapter::{resolve_limit, LimitContext};
use base::constants::limit_constants::AVATAR_MAX_SIZE;

pub fn get_avatar_max_size() -> f64 {
    resolve_limit("avatar_max_size", AVATAR_MAX_SIZE as f64, &LimitContext::default())
}
