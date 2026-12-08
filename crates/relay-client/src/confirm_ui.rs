//! "Confirm it's you" before a risky action. The server refuses such an action
//! with `CONFIRMATION_REQUIRED` until this session confirms the account again.
//! The app keeps the refused action, asks for the password (and an
//! authenticator or recovery code when the account has one), then repeats it.
//! Secrets live only in this dialog and are wiped when it closes.
use super::*;
use serde_json::{json, Value};
use zeroize::{Zeroize, Zeroizing};

/// Requests the server may refuse until the account is confirmed. Only these
/// are remembered for a retry, so no other request body is kept in memory.
pub(super) fn gated(method: AdminMethod, path: &str) -> bool {
    match method {
        AdminMethod::Post => {
            path == "/api/password/recovery-code"
                || path == "/api/admin/restore"
                || (path.starts_with("/api/members/") && path.ends_with("/password-reset"))
        }
        AdminMethod::Delete => path.starts_with("/api/passkeys/"),
        _ => false,
    }
}

/// The action to repeat once the account is confirmed.
pub(super) enum Retry {
    Admin {
        method: AdminMethod,
        path: String,
        body: Value,
        key: String,
    },
    DataExport {
        path: std::path::PathBuf,
    },
    PasskeyRegister {
        name: String,
    },
}

#[derive(Default)]
pub(super) struct State {
    /// Gated requests in flight, by request id.
    sent: HashMap<u64, (AdminMethod, String, Value)>,
    retry: Option<Retry>,
    origin: Option<CommandOrigin>,
    password: Zeroizing<String>,
    code: Zeroizing<String>,
    needs_code: bool,
    error: Option<String>,
    pending: Option<String>,
}

impl State {
    pub(super) fn remember(&mut self, request_id: u64, method: AdminMethod, path: &str, body: &Value) {
        if gated(method, path) {
            self.sent.insert(request_id, (method, path.to_owned(), body.clone()));
        }
    }
    pub(super) fn forget(&mut self, request_id: u64) -> Option<(AdminMethod, String, Value)> {
        self.sent.remove(&request_id)
    }
    pub(super) fn open(&self) -> bool {
        self.retry.is_some()
    }
    fn close(&mut self) {
        self.retry = None;
        self.origin = None;
        self.password.zeroize();
        self.code.zeroize();
        self.needs_code = false;
        self.error = None;
        self.pending = None;
    }
}

impl RelayApp {
    /// Open the dialog for an action the server just refused.
    pub(super) fn ask_confirmation(&mut self, retry: Retry) {
        self.confirm_ui.close();
        self.confirm_ui.origin = self.command_origin();
        self.confirm_ui.retry = Some(retry);
        self.error = None;
    }

    /// A refused admin request. Returns true when the dialog took it over.
    pub(super) fn admin_needs_confirmation(&mut self, request_id: u64, key: &str, error: &str) -> bool {
        let sent = self.confirm_ui.forget(request_id);
        if error != relay_protocol::CONFIRMATION_REQUIRED {
            return false;
        }
        let Some((method, path, body)) = sent else {
            return false;
        };
        self.ask_confirmation(Retry::Admin {
            method,
            path,
            body,
            key: key.to_owned(),
        });
        true
    }

    /// The answer to `/api/account/confirm`. Returns true when it was ours.
    pub(super) fn confirmation_answered(&mut self, key: &str, error: Option<String>) -> bool {
        if self.confirm_ui.pending.as_deref() != Some(key) {
            return key.starts_with("confirm:");
        }
        self.confirm_ui.pending = None;
        if let Some(error) = error {
            if matches!(
                error.as_str(),
                relay_protocol::AUTHENTICATOR_REQUIRED | relay_protocol::AUTHENTICATOR_INVALID
            ) {
                self.confirm_ui.needs_code = true;
            }
            self.confirm_ui.code.zeroize();
            self.confirm_ui.error = Some(error);
            return true;
        }
        let origin = self.confirm_ui.origin.clone();
        let retry = self.confirm_ui.retry.take();
        self.confirm_ui.close();
        if origin != self.command_origin() {
            self.error = Some("You switched communities. Try the action again.".into());
            return true;
        }
        match retry {
            Some(Retry::Admin {
                method,
                path,
                body,
                key,
            }) => self.admin_request(method, path, body, key),
            Some(Retry::DataExport { path }) => self.export_account_data(path),
            Some(Retry::PasskeyRegister { name }) => {
                self.passkey_request(PasskeyAction::Register { name }, "passkey:register");
            }
            None => {}
        }
        true
    }

    /// Sends a Windows Hello step; its answer arrives like an admin request's.
    pub(super) fn passkey_request(&mut self, action: PasskeyAction, key: &str) -> bool {
        let Some(origin) = self.command_origin() else {
            self.error = Some("Connect to a community first.".into());
            return false;
        };
        let request_id = self.next_request();
        if let Err(error) = self.network.send(Command::Passkey {
            origin,
            action,
            request_id,
        }) {
            self.error = Some(error);
            return false;
        }
        self.admin_requests.insert(request_id, key.to_owned());
        true
    }

    fn confirm_with_passkey(&mut self) {
        if self.confirm_ui.pending.is_some() {
            return;
        }
        let key = format!("confirm:passkey:{}", self.next_request());
        self.confirm_ui.error = None;
        if self.passkey_request(PasskeyAction::Confirm, &key) {
            self.confirm_ui.pending = Some(key);
        }
    }

    fn submit_confirmation(&mut self) {
        if self.confirm_ui.pending.is_some() || self.confirm_ui.password.is_empty() {
            return;
        }
        let key = format!("confirm:account:{}", self.next_request());
        self.confirm_ui.error = None;
        self.admin_request(
            AdminMethod::Post,
            "/api/account/confirm".into(),
            json!({
                "password": self.confirm_ui.password.as_str(),
                "second_factor": self.confirm_ui.code.trim(),
            }),
            key.clone(),
        );
        if self.admin_requests.values().any(|pending| pending == &key) {
            self.confirm_ui.pending = Some(key);
        }
    }

    pub(super) fn confirmation_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_ui.open() {
            return;
        }
        if self.confirm_ui.origin != self.command_origin() {
            self.confirm_ui.close();
            return;
        }
        let what = match &self.confirm_ui.retry {
            Some(Retry::DataExport { .. }) => "download your data",
            Some(Retry::PasskeyRegister { .. }) => "add a passkey",
            Some(Retry::Admin { path, .. }) if path.starts_with("/api/passkeys/") => "remove a passkey",
            Some(Retry::Admin { path, .. }) if path == "/api/admin/restore" => "restore this backup",
            Some(Retry::Admin { path, .. }) if path.ends_with("/password-reset") => {
                "create a password reset code"
            }
            _ => "create a recovery code",
        };
        let mut open = true;
        let mut submit = false;
        let mut use_passkey = false;
        let window = desktop_ui::dialog(ctx, "Confirm it's you")
            .id(egui::Id::new("confirm-account"))
            .open(&mut open)
            .collapsible(false)
            .default_width(380.0);
        if host_setup_ui::show_with_header(ctx, window, "Confirm it's you", |ui| {
            ui.label(format!(
                "To {what}, enter your community password again. This stays confirmed for 5 minutes on this PC."
            ));
            ui.add_space(6.0);
            super::authenticator_ui::secret_field(ui, "Password", &mut self.confirm_ui.password, 256);
            if self.confirm_ui.needs_code {
                super::authenticator_ui::secret_field(
                    ui,
                    "Authenticator or recovery code",
                    &mut self.confirm_ui.code,
                    64,
                );
            }
            if let Some(error) = &self.confirm_ui.error {
                ui.label(RichText::new(error).color(c_bad()));
            }
            ui.add_space(6.0);
            let ready = self.confirm_ui.pending.is_none()
                && !self.confirm_ui.password.is_empty()
                && (!self.confirm_ui.needs_code || !self.confirm_ui.code.trim().is_empty());
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(ready, primary("Confirm")).clicked() || (ready && entered) {
                submit = true;
            }
            if crate::passkeys::available()
                && ui
                    .add_enabled(self.confirm_ui.pending.is_none(), secondary("Use a passkey instead"))
                    .on_hover_text("Windows Hello checks your PIN, face or fingerprint.")
                    .clicked()
            {
                use_passkey = true;
            }
            if self.confirm_ui.pending.is_some() {
                ui.label(RichText::new("Checking…").color(c_muted()));
            }
        }) {
            open = false;
        }
        if submit {
            self.submit_confirmation();
        }
        if use_passkey {
            self.confirm_with_passkey();
        }
        if !open {
            self.confirm_ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_risky_requests_are_kept_for_a_retry() {
        for path in [
            "/api/password/recovery-code",
            "/api/admin/restore",
            "/api/members/abc/password-reset",
        ] {
            assert!(gated(AdminMethod::Post, path), "{path}");
        }
        // Bodies with secrets (authenticator, password change) are never kept.
        for path in ["/api/authenticator", "/api/password", "/api/account/confirm", "/api/reports"] {
            assert!(!gated(AdminMethod::Post, path), "{path}");
        }
        assert!(!gated(AdminMethod::Get, "/api/admin/restore"));
        let mut state = State::default();
        state.remember(7, AdminMethod::Post, "/api/authenticator", &json!({"password":"x"}));
        assert!(state.forget(7).is_none());
        state.remember(8, AdminMethod::Post, "/api/admin/restore", &json!({"backup_id":"b"}));
        assert_eq!(state.forget(8).unwrap().1, "/api/admin/restore");
    }
}
