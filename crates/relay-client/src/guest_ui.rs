//! A guest's own controls: keep the place with a password, and the warning
//! before signing out loses it.
use super::*;

const SIGN_OUT_WARNING: &str =
    "You joined as a guest. If you sign out, your place and your messages on this PC are gone. Keep your place first?";

impl RelayApp {
    pub(super) fn signed_in_as_guest(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.user.role == relay_protocol::GUEST_ROLE)
    }

    /// On the server's overview page, above "Sign out of this community".
    pub(super) fn guest_place_ui(&mut self, ui: &mut egui::Ui) {
        if !self.signed_in_as_guest() {
            return;
        }
        ui.add_space(12.0);
        routing_ui::status_card(ui, |ui| {
            ui.label(RichText::new("Keep your place").strong());
            ui.add(
                egui::Label::new(
                    RichText::new(if self.guests.confirm_sign_out {
                        SIGN_OUT_WARNING
                    } else {
                        "You joined as a guest. Choose a username and password to keep your place and sign in from other PCs. Unused guest places are removed after 30 days."
                    })
                    .color(if self.guests.confirm_sign_out { c_bad() } else { c_muted() }),
                )
                .wrap(true),
            );
            ui.add_space(8.0);
            field(ui, "USERNAME", &mut self.guests.keep_username, false);
            let password = field(ui, "PASSWORD", &mut self.guests.keep_password, true);
            ui.label(
                RichText::new("Use at least 10 characters.")
                    .size(font_size(12.0))
                    .color(c_muted()),
            );
            ui.add_space(8.0);
            let ready = !self.busy
                && !self.guests.keep_username.trim().is_empty()
                && !self.guests.keep_password.is_empty();
            let submit = ui.add_enabled(ready, primary("Keep my place")).clicked()
                || (ready && password.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if submit {
                if let Some(origin) = self.command_origin() {
                    self.busy = true;
                    self.guests.confirm_sign_out = false;
                    let keep = Command::GuestKeep {
                        origin,
                        username: self.guests.keep_username.trim().to_owned(),
                        password: std::mem::take(&mut self.guests.keep_password),
                    };
                    self.send(keep);
                }
            }
            if self.guests.confirm_sign_out {
                ui.add_space(8.0);
                if ui.add(danger_link("Sign out anyway")).clicked() {
                    self.guests.confirm_sign_out = false;
                    self.save_preferences();
                    self.stop_media();
                    self.send(Command::Logout);
                    self.settings_open = false;
                }
            }
        });
    }

    /// Every sign-out button asks this first. A guest sees the warning on the
    /// server's overview page instead of being signed out.
    pub(super) fn guest_sign_out_held(&mut self) -> bool {
        if !self.signed_in_as_guest() {
            return false;
        }
        self.guests.confirm_sign_out = true;
        self.settings_open = true;
        self.settings_tab = SettingsTab::Server;
        self.admin_ui.select_section("overview");
        true
    }
}
