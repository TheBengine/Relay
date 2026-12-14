#![allow(dead_code)] // Wired by the relay-web window, which is not built yet.
//! "Updates" for the new UI (panel `updates`, row R61). It reads the same
//! controller state as `Controller::show` and offers the same buttons with
//! the same conditions; keep the two in step.

use super::*;
use crate::relay_web::panel::{Action, Block, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode};

impl Controller {
    pub(crate) fn web_panel(&self, in_call: bool, hosting: bool, busy_work: bool) -> PanelView {
        let mut section = Section::new("relay-updates", "Updates", Some("Choose when to download a new version of Relay."));
        let releases = Block::Link { text: "View all releases".into(), url: RELEASES_URL.into() };
        if self.notices_enabled {
            let message = if self.notice_job.is_some() {
                "Checking GitHub for a newer release…"
            } else if self.notice_failed {
                "Couldn't check GitHub. You can try again or view the releases."
            } else if self.notice.is_some() {
                "A new Relay preview is available."
            } else if self.notice_checked {
                "No newer published build was found."
            } else {
                "Relay can check GitHub for a newer preview."
            };
            section.blocks.push(Block::Text { text: message.into() });
            if let Some(notice) = &self.notice {
                section.blocks.push(Block::Link { text: format!("Download {}", notice.tag), url: notice.url.clone() });
            }
            section.blocks.push(Block::Note { text: "For this preview, updates open on GitHub and you run the installer. Automatic installation will be available once signed updates are configured.".into() });
            let can_check = self.notice_job.is_none() && self.retry_at.is_none_or(|at| Instant::now() >= at);
            section.actions.push(Action::new("check", "Check for updates", Variant::Secondary).enabled(can_check));
            section.blocks.push(releases);
            return PanelView { sections: vec![section], ..Default::default() };
        }
        let message = match &self.state {
            State::Disabled => "Online updates aren't available in this build. Use a new Relay installer to update.",
            State::Unavailable => "Relay couldn't safely prepare updates. Use a new Relay installer to update.",
            State::Idle => "Ready to check for updates.",
            State::Checking => "Checking for updates…",
            State::Current => "You're up to date.",
            State::Available(_) => "A new version is available.",
            State::Downloading => "Downloading and checking the update…",
            State::Cancelling => "Stopping the update operation…",
            State::Ready(ready) if self.updates_in_place(ready.release()) => "Update ready.",
            State::Ready(_) => "Download verified. Run the installer to finish this update.",
            State::Failed => "Couldn't check or verify the update. Try again in a moment.",
        };
        section.blocks.push(Block::Text { text: message.into() });
        if matches!(self.state, State::Downloading) {
            let (value, text) = download_progress_label(self.worker.as_ref().and_then(Worker::download_progress));
            section.blocks.push(Block::Progress { value, text });
        }
        if matches!(self.state, State::Disabled | State::Unavailable) {
            section.blocks.push(releases);
        }
        if let State::Available(release) = &self.state {
            section.blocks.push(Block::Text { text: format!("Relay {}", release.version) });
            if !release.notes.is_empty() {
                section.blocks.push(Block::Note { text: release.notes.clone() });
            }
        }
        let busy = matches!(self.state, State::Checking | State::Downloading | State::Cancelling) || self.preparing_install();
        let can_check = self.worker.is_some() && !busy && self.retry_at.is_none_or(|at| Instant::now() >= at);
        section.actions.push(Action::new("check", "Check for updates", Variant::Secondary).enabled(can_check));
        if let State::Available(release) = &self.state {
            let restart = self.updates_in_place(release);
            if in_call {
                section.blocks.push(Block::Note { text: "Leave the call before downloading an update.".into() });
            }
            if restart {
                section.actions.push(Action::new("update_restart", "Update and restart", Variant::Primary).enabled(install_allowed(in_call, hosting, busy_work, true)));

                if busy_work {
                    section.blocks.push(Block::Note { text: "Finish pending work to update.".into() });
                }
            }
            section.actions.push(Action::new("download", if restart { "Download only" } else { "Download update" }, Variant::Secondary).enabled(!in_call));
        }
        if matches!(self.state, State::Checking | State::Downloading) {
            section.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
        }
        if let State::Ready(ready) = &self.state {
            let in_place = self.updates_in_place(ready.release());
            if self.web_can_hand_off(ready.release()) {
                if self.preparing_install() {
                    section.blocks.push(Block::Status { text: "Preparing update… Relay will close when the installer is ready.".into(), busy: true });
                    section.actions.push(Action::new("cancel_install", "Cancel installation", Variant::Secondary));
                } else {
                    section.actions.push(
                        Action::new("install", if in_place { "Update and restart" } else { "Install and reopen Relay" }, Variant::Primary)
                            .enabled(install_allowed(in_call, hosting, busy_work, in_place)),
                    );
                }
            }
            if in_call {
                section.blocks.push(Block::Note { text: "Leave the call before installing an update.".into() });
            }
            if busy_work {
                section.blocks.push(Block::Note { text: "Finish pending work before updating.".into() });
            } else if hosting && !in_place {
                section.blocks.push(Block::Note { text: "Stop your local server normally and wait for other operations before installing.".into() });
            }
            if !self.preparing_install() {
                section.actions.push(Action::new("show_download", "Show download", Variant::Secondary));
            }
        }
        let can_restart = match &self.state {
            State::Available(release) => self.updates_in_place(release),
            State::Ready(ready) => self.updates_in_place(ready.release()),
            _ => false,
        };
        if can_restart && !self.preparing_install() {
            if hosting {
                section.blocks.push(Block::Note { text: "Automatic updates wait while you host a server. Updating now disconnects its members.".into() });
            }
            if self.auto_postponed {
                section.blocks.push(Block::Note { text: "Automatic installation paused until you reopen Relay.".into() });
            } else {
                section.actions.push(Action::new("later", "Later", Variant::Secondary));
            }
        }
        if let Some(error) = &self.install_error {
            section.blocks.push(Block::Error { text: error.clone() });
        }
        PanelView { sections: vec![section], ..Default::default() }
    }

    /// The panel plus the "Automatically check for updates" switch the egui
    /// Advanced page shows under it (field `automatic_update_checks`).
    pub(crate) fn web_panel_with_auto(&self, in_call: bool, hosting: bool, busy_work: bool, automatic_checks: bool) -> PanelView {
        let mut view = self.web_panel(in_call, hosting, busy_work);
        if let Some(section) = view.sections.first_mut() {
            section.fields.push(Field::check(
                "automatic_update_checks",
                "Automatically check for updates",
                "Check after startup and every six hours. An installed copy then downloads and verifies a new version by itself and restarts after two minutes without use, never during a call, local hosting or pending work. Later or Cancel pauses automatic installation until Relay starts again. Update and restart installs at once.",
                automatic_checks,
            ));
        }
        view
    }

    #[cfg(windows)]
    fn web_can_hand_off(&self, release: &Release) -> bool {
        self.can_hand_off(release)
    }

    #[cfg(not(windows))]
    fn web_can_hand_off(&self, _release: &Release) -> bool {
        false
    }

    /// A button of the panel, with the same checks `show` applies before acting.
    pub(crate) fn web_action(
        &mut self,
        ctx: &egui::Context,
        action: &str,
        in_call: bool,
        hosting: bool,
        busy_work: bool,
    ) -> Result<(), ApiError> {
        let refused = || ApiError::new(ErrorCode::Busy, "This is not possible right now. The page shows why.");
        let view = self.web_panel(in_call, hosting, busy_work);
        let allowed = view.sections.iter().flat_map(|s| &s.actions).any(|a| a.id == action && a.enabled);
        if !allowed {
            return Err(refused());
        }
        match action {
            "check" => self.check(ctx),
            "update_restart" => self.download(ctx, true),
            "download" => {
                self.postpone();
                self.download(ctx, false);
            }
            "later" => self.postpone(),
            "cancel" => {
                self.postpone();
                self.cancel_download();
            }
            #[cfg(windows)]
            "install" => self.approve_install(ctx),
            #[cfg(windows)]
            "cancel_install" => {
                self.postpone();
                self.cancel_install();
            }
            "show_download" => {
                if let State::Ready(ready) = &self.state {
                    if ready.download_directory().and_then(show_folder).is_err() {
                        self.failed();
                    }
                }
            }
            other => return Err(ApiError::new(ErrorCode::UnknownMethod, format!("Unknown update action `{other}`"))),
        }
        Ok(())
    }
}
