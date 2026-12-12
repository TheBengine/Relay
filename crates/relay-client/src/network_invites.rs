//! Creating a community invitation (`Command::Invite`, `Command::InviteWith`).
use super::*;

impl Worker {
    /// Creates an invitation and answers with `Update::Invite`, or
    /// `Update::InviteFailed` when the caller gave a request id.
    ///
    /// `limits` (uses, seconds) is only for open communities: an end-to-end
    /// encrypted community's invitation carries a one-time device check and
    /// always works once, for the server's default 24 hours.
    pub(super) fn create_invite(
        &mut self,
        origin: CommandOrigin,
        request_id: Option<u64>,
        limits: Option<(u32, u64)>,
    ) -> Result<(), String> {
        let result = (|| -> Result<(String, Option<crate::invite_proof::InviteProof>), String> {
            self.command_connection(&origin)?;
            let open = self.connection.as_ref().is_some_and(|c| c.chat.is_open());
            if let Some((uses, seconds)) = limits {
                if !open {
                    return Err("Invitations to an end-to-end encrypted community work once and for 24 hours.".into());
                }
                if !(1..=1000).contains(&uses) || !(60..=30 * 86_400).contains(&seconds) {
                    return Err(
                        "Choose 1 to 1000 uses and a lifetime from 1 minute to 30 days.".into(),
                    );
                }
            }
            // A verifiable invitation needs this device's encryption keys. If
            // they are not ready the invitation is created as before, without.
            let verifiable = !open && self.ensure_crypto().is_ok();
            let body = match limits {
                Some((uses, seconds)) => {
                    serde_json::json!({"max_uses": uses, "expires_in": seconds})
                }
                // One use, stated explicitly; the server's default lifetime is 24 hours.
                None if verifiable => serde_json::json!({"max_uses": 1}),
                None => serde_json::json!({}),
            };
            let value: serde_json::Value = self.post("/api/invites", &body)?;
            let code: String = value["code"].as_str().unwrap_or_default().into();
            let proof = if verifiable {
                self.issue_invitation_proof(&value)
            } else {
                None
            };
            self.publish_invitation_locator(&code);
            Ok((code, proof))
        })();
        match result {
            Ok((code, proof)) => self.emit(Update::Invite {
                origin,
                code,
                request_id,
                proof,
            }),
            Err(error) => {
                if let Some(request_id) = request_id {
                    self.emit(Update::InviteFailed {
                        origin,
                        request_id,
                        error,
                    });
                } else {
                    return Err(error);
                }
            }
        }
        Ok(())
    }
}
