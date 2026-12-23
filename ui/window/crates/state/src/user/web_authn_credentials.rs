// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/WebAuthnCredentials.ts

#[derive(Default)]
pub struct WebAuthnCredentialsStore {}

rx::store!(pub fn web_authn_credentials() -> WebAuthnCredentialsStore = WebAuthnCredentialsStore::default(););
