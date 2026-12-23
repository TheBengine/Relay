// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/SyncedFieldBudget.ts

pub const DEFAULT_SYNCED_FIELD_MAX_ENCODED_BYTES: usize = 65_536;

pub const FAVORITE_GIF_MAX_ENCODED_BYTES: usize = 384 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversizePushDecision {
    WithinBudget,
    PushShrinks,
    Drop,
}

pub fn decide_oversize_push(encoded_bytes: usize, max_encoded_bytes: usize, last_prepared_bytes: Option<usize>) -> OversizePushDecision {
    if encoded_bytes <= max_encoded_bytes {
        OversizePushDecision::WithinBudget
    } else if last_prepared_bytes.is_some_and(|last| encoded_bytes < last) {
        OversizePushDecision::PushShrinks
    } else {
        OversizePushDecision::Drop
    }
}
