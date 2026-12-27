use super::*;
use super::discord_host::LocalControl;
use crate::community::account_destination;
use serde_json::json;

impl Worker {
    pub(super) fn confirm_login_authority(
        &self,
        url: &str,
        expected: Option<&str>,
        invited: Option<&handover::RoutePin>,
    ) -> Result<Option<handover::RoutePin>, String> {
        let remembered = crate::credential_vault::load(url)?;
        let known = self
            .connection
            .as_ref()
            .filter(|c| c.url == url)
            .or_else(|| self.saved_connections.get(url).map(|c| &c.connection))
            .and_then(|c| c.chat.authority.as_ref())
            .or_else(|| {
                remembered
                    .as_ref()
                    .and_then(|r| r.authority.as_ref())
                    .map(|r| &r.pin)
            });
        let known = match known {
            Some(pin) if self.replaced_on_this_pc(url, expected, pin) => None,
            known => known,
        };
        let mut pins = Vec::new();
        for pin in [invited, known].into_iter().flatten() {
            if expected.is_some_and(|id| id != pin.server_id) || !crate::host_route::valid_pin(pin)
            {
                return Err(crate::host_route::REFUSED.into());
            }
            if !pins.contains(pin) {
                pins.push(pin.clone());
            }
        }
        crate::host_route::confirm_login(url, &pins)
    }

    /// The saved login names a server that this PC hosted before, and this PC
    /// now hosts another one at the same address: its data was deleted or a new
    /// server was made. Only the new server's own runtime record on this PC
    /// proves that; any other server that answers is still refused. Nothing is
    /// deleted here: the new login replaces the saved one once it works.
    pub(super) fn replaced_on_this_pc(
        &self,
        url: &str,
        server_id: Option<&str>,
        saved: &handover::RoutePin,
    ) -> bool {
        if !crate::local_host::is_local_url(url) || server_id == Some(saved.server_id.as_str()) {
            return false;
        }
        let answering = match server_id {
            Some(id) => id.to_owned(),
            None => match check_server_for_login(&self.http, url) {
                Ok(summary) => summary.server_id,
                Err(_) => return false,
            },
        };
        answering != saved.server_id && LocalControl::for_server(url, &answering).is_ok()
    }

    #[allow(clippy::too_many_arguments)] // one argument per field of the login command it serves
    pub(super) fn account_login_begin(
        &mut self,
        authority: Option<handover::RoutePin>,
        url: String,
        expected: Option<String>,
        invite: zeroize::Zeroizing<String>,
        register: bool,
        initial_protection: Option<ProtectionLevel>,
        request_id: u64,
    ) -> Result<(), String> {
        let url = account_destination(&url)?;
        let summary = check_server_for_login(&self.http, &url)?;
        if expected.is_some_and(|id| id != summary.server_id) {
            return Err(IDENTITY_CHANGED.into());
        }
        self.confirm_login_authority(&url, Some(&summary.server_id), authority.as_ref())?;
        let data:serde_json::Value=parse(self.http.post(crate::embedded_network::endpoint(&format!("{url}/api/account-login/challenge")))
            .json(&json!({"destination":url,"invite":invite.as_str(),"register":register,"initial_protection":initial_protection})).send().map_err(network_error)?)?;
        if data["server_id"].as_str() != Some(summary.server_id.as_str()) {
            return Err(IDENTITY_CHANGED.into());
        }
        // Any server reachable here, including one this PC created a moment
        // ago, is only treated as this PC's own when its runtime record proves it.
        let local_owner = crate::local_host::is_local_url(&url)
            && LocalControl::for_server(&url, &summary.server_id).is_ok();
        self.emit(Update::AccountLoginChallenge {
            url,
            data,
            request_id,
            local_owner,
        });
        Ok(())
    }
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)] // one argument per field of the login command it serves
    pub(super) fn account_login_finish(
        &mut self,
        authority: Option<handover::RoutePin>,
        url: String,
        expected: String,
        challenge: String,
        proof: zeroize::Zeroizing<String>,
        cancel: Arc<AtomicBool>,
        request_id: u64,
    ) -> Result<(), String> {
        self.account_login_finish_as(
            authority, url, expected, challenge, proof, cancel, request_id, false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn account_login_finish_as(
        &mut self,
        authority: Option<handover::RoutePin>,
        url: String,
        expected: String,
        challenge: String,
        proof: zeroize::Zeroizing<String>,
        cancel: Arc<AtomicBool>,
        request_id: u64,
        local_owner: bool,
    ) -> Result<(), String> {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let url = account_destination(&url)?;
        let summary = check_server_for_login(&self.http, &url)?;
        if summary.server_id != expected {
            return Err(IDENTITY_CHANGED.into());
        }
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let authority = self.confirm_login_authority(&url, Some(&expected), authority.as_ref())?;
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let body = json!({"challenge_id":challenge,"id_token":proof.as_str()});
        let session: Session = if local_owner {
            // Proven again right before the secret and the identity are sent:
            // the server answering now must be the one this PC started.
            let control = LocalControl::for_server(&url, &expected)?;
            parse(
                control
                    .request(reqwest::Method::POST, "/api/local/account-login")?
                    // The server checks the identity with the account service.
                    .timeout(Duration::from_secs(30))
                    .json(&body)
                    .send()
                    .map_err(network_error)?,
            )?
        } else {
            parse(
                self.http
                    .post(crate::embedded_network::endpoint(&format!(
                        "{url}/api/account-login"
                    )))
                    .json(&body)
                    .send()
                    .map_err(network_error)?,
            )?
        };
        if cancel.load(Ordering::Acquire) {
            let _ = self
                .http
                .post(crate::embedded_network::endpoint(&format!(
                    "{url}/api/logout"
                )))
                .bearer_auth(&session.token)
                .send();
            return Ok(());
        }
        self.adopt_session_checked(
            url,
            Some(expected),
            session,
            Some((cancel, request_id)),
            None,
            authority,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn global_account_proofs_require_a_protected_destination() {
        for address in [
            "https://community.example.test",
            "http://127.0.0.1:4580",
            "http://[::1]:4580",
            &format!("http://{}.iroh:4580", "a".repeat(64)),
        ] {
            assert!(account_destination(address).is_ok(), "{address}");
        }
        for address in [
            "http://192.168.111.6:4580",
            "http://ordinary.example.test",
            "http://not-a-peer.iroh",
            // Only the helper's port is carried by iroh; any other port would
            // leave this PC as plain HTTP to whoever answers for the name.
            &format!("http://{}.iroh", "a".repeat(64)),
            &format!("http://{}.iroh:4581", "a".repeat(64)),
            "https://user:password@example.test",
        ] {
            assert!(account_destination(address).is_err(), "{address}");
        }
    }
}
