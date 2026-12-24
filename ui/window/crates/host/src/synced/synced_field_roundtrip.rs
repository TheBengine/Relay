// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/SyncedFieldRoundtrip.ts

/// Whether a store that took `candidate` becomes the same message again. The source tries it on a copy of the store before every
/// push; a store cannot be copied here, so the tests of a store ask this with a new one.
pub fn verify_roundtrip_stability<T, M: PartialEq>(
    probe_store: &T,
    to_message: impl Fn(&T) -> M,
    apply_message: impl Fn(&T, &M),
    candidate: &M,
) -> bool {
    apply_message(probe_store, candidate);
    to_message(probe_store) == *candidate
}
