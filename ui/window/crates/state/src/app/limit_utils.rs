// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/LimitUtils.ts

use base::Str;
use std::collections::BTreeMap;

pub fn is_limit_toggle_enabled(limits: &BTreeMap<Str, f64>, feature: &str) -> bool {
    limits.get(feature).is_some_and(|value| *value > 0.0)
}
