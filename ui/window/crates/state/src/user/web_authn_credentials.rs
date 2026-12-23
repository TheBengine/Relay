// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/WebAuthnCredentials.ts

use base::wire::WebAuthnCredential;
use host::log::Logger;
use rx::Obs;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("WebAuthnCredentials");

#[derive(Default)]
pub struct WebAuthnCredentialsStore {
    credentials: Obs<Rc<[WebAuthnCredential]>>,
}

impl WebAuthnCredentialsStore {
    pub fn set_credentials(&self, credentials: &[WebAuthnCredential]) {
        self.credentials.set(credentials.into());
        LOGGER.debug(format!("Set WebAuthn credentials: {}", credentials.len()));
    }

    pub fn handle_gateway_ready(&self, credentials: Option<&[WebAuthnCredential]>) {
        self.set_credentials(credentials.unwrap_or_default());
    }

    pub fn credentials(&self) -> Rc<[WebAuthnCredential]> {
        self.credentials.get()
    }
}

rx::store!(pub fn web_authn_credentials() -> WebAuthnCredentialsStore = WebAuthnCredentialsStore::default(););
