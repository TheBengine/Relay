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
            State::Failed(problem) => problem,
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
            section.blocks.push(Block::Text { text: if release.channel == "early" {
                format!("Relay {}, before everybody else gets it", release.version)
            } else {
                format!("Relay {}", release.version)
            } });
            if !release.notes.is_empty() {
                section.blocks.push(Block::Note { text: release.notes.clone() });
            }
        }
        let busy = matches!(self.state, State::Checking | State::Downloading | State::Cancelling) || self.preparing_install();
        let can_check = self.worker.is_some() && !busy && !matches!(self.state, State::Ready(_)) && self.retry_at.is_none_or(|at| Instant::now() >= at);
        section.actions.push(Action::new("check", "Check for updates", Variant::Secondary).enabled(can_check));
        if matches!(self.state, State::Available(_)) {
            if in_call {
                section.blocks.push(Block::Note { text: "Leave the call before downloading an update.".into() });
            }
            section.actions.push(Action::new("download", "Download update", Variant::Primary).enabled(!in_call));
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
                    let mut action = if in_place {
                        // Reject stale clicks if the package or hosting state changed.
                        let id = format!("restart_{}_{}", hosting, ready.release().installer_sha256);
                        Action::new(&id, "Restart", Variant::Primary)
                    } else {
                        Action::new("install", "Install and reopen Relay", Variant::Primary)
                    };
                    if hosting && in_place {
                        action = action.confirm("Restart", "Restarting Relay disconnects members of your local server.", "Restart", None);
                    }
                    section.actions.push(action.enabled(install_allowed(in_call, hosting, busy_work, in_place)));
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
        let can_postpone = match &self.state {
            State::Available(release) => self.updates_in_place(release),
            _ => false,
        };
        if can_postpone && !self.preparing_install() {
            if hosting {
                section.blocks.push(Block::Note { text: "Restarting for the update disconnects the members of the server on this PC.".into() });
            }
            if self.auto_postponed {
                section.blocks.push(Block::Note { text: "Automatic downloads paused until you reopen Relay.".into() });
            } else {
                section.actions.push(Action::new("later", "Later", Variant::Secondary));
            }
        }
        if let Some(error) = &self.install_error {
            section.blocks.push(Block::Error { text: error.clone() });
        }
        PanelView { sections: vec![section], ..Default::default() }
    }

    /// The panel plus its two switches.
    pub(crate) fn web_panel_with_auto(&self, in_call: bool, hosting: bool, busy_work: bool, automatic_checks: bool, early: bool) -> PanelView {
        let mut view = self.web_panel(in_call, hosting, busy_work);
        if let Some(section) = view.sections.first_mut() {
            section.fields.push(Field::check(
                "automatic_update_checks",
                "Automatically check for updates",
                "Check after startup and every six hours. Relay downloads and verifies updates automatically when installed. Choose Restart at the top of Relay to apply an update.",
                automatic_checks,
            ));
            if self.worker.is_some() {
                section.fields.push(Field::check(
                    "early_updates",
                    "Get new versions early",
                    "Try a new Relay a day or two before everybody else gets it, and tell us what doesn't work. It may have more faults than usual.",
                    early,
                ));
            }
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
            "download" => {
                self.postpone();
                self.download(ctx);
            }
            "later" => self.postpone(),
            "cancel" => {
                self.postpone();
                self.cancel_download();
            }
            #[cfg(windows)]
            id if id == "install" || id.starts_with("restart_") => self.approve_install(ctx),
            #[cfg(windows)]
            "cancel_install" => {
                self.postpone();
                self.cancel_install();
            }
            "show_download" => {
                if let State::Ready(ready) = &self.state {
                    if ready.download_directory().and_then(show_folder).is_err() {
                        self.failed("");
                    }
                }
            }
            other => return Err(ApiError::new(ErrorCode::UnknownMethod, format!("Unknown update action `{other}`"))),
        }
        Ok(())
    }
}
