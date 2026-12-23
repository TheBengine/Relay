// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeConfig.ts

use base::Str;

#[derive(Default)]
pub struct RuntimeConfigStore {}

impl RuntimeConfigStore {
    pub fn uses_unique_usernames(&self) -> bool {
        false
    }
    /// `account_identity_modes`
    pub fn account_identity(&self) -> Str {
        Str::Static(base::constants::account_identity_constants::account_identity_modes::USERNAME)
    }
    /// `verificationBasis` is `local_credential`.
    pub fn verifies_by_local_credential(&self) -> bool {
        true
    }
}

rx::store!(pub fn runtime_config() -> RuntimeConfigStore = RuntimeConfigStore::default(););
