// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/trusted_domain/state/TrustedDomain.ts

#[derive(Default)]
pub struct TrustedDomainStore {}

rx::store!(pub fn trusted_domain() -> TrustedDomainStore = TrustedDomainStore::default(););
