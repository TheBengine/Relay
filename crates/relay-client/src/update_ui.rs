use eframe::egui;
use relay_updater::{
    Check, InstalledRelease, Outcome, Poll, PreparedInstaller, Publisher, Release, Worker,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod handoff;
mod release_notice;
// The same page for the new UI (a Relay panel), reading this controller's state.
#[cfg(feature = "web-ui")]
mod web_panel;

const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// An automatic update restarts Relay only after this long without input.
const IDLE_BEFORE_RESTART: Duration = Duration::from_secs(2 * 60);
const RELEASES_URL: &str = "https://github.com/TheBengine/Relay/releases";

enum State {
    Disabled,
    Unavailable,
    Idle,
    Checking,
    Current,
    Available(Box<Release>),
    Downloading,
    Cancelling,
    Ready(Box<PreparedInstaller>),
    Failed,
}

pub(crate) struct Controller {
    state: State,
    worker: Option<Worker>,
    retry_at: Option<Instant>,
    #[cfg(windows)]
    install: Option<handoff::Job>,
    #[cfg(windows)]
    waiting: Option<relay_updater::handoff::WaitingInstaller>,
    install_error: Option<String>,
    // One explicit click approves only these verified release contents. A
    // cancelled/busy operation never resumes installation on its own.
    install_consent: Option<Box<Release>>,
    download_release: Option<Box<Release>>,
    // GitHub notices never grant download verification or installation permission.
    notices_enabled: bool,
    notice_job: Option<release_notice::Worker>,
    notice: Option<release_notice::Notice>,
    notice_checked: bool,
    notice_failed: bool,
    next_check: Instant,
    banner_hidden: bool,
    last_available: Option<String>,
    // This installed copy can take the current release in place (checked once
    // per release); portable or partial copies keep the manual installer path.
    in_place: bool,
    // The update was started by Relay itself: install only while the person
    // is away, and retry quietly instead of showing pause messages.
    install_when_idle: bool,
    // Later or Cancel stops automatic updating until Relay starts again.
    auto_postponed: bool,
    unsent_draft: bool,
    last_input: Instant,
}

impl Controller {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut controller = Self::from_policy(
            relay_updater::bundled_publisher(),
            InstalledRelease {
                version: env!("CARGO_PKG_VERSION").into(),
                sequence: option_env!("RELAY_BUILD_SEQUENCE").unwrap_or("").into(),
            },
            |channel| {
                let profile = std::env::var_os("RELAY_PROFILE_DIR").map(PathBuf::from);
                update_directory(channel, profile)
            },
            ctx,
        );
        // Only the intentionally unconfigured preview gets the informational fallback.
        // A broken configured publisher must not silently fall back to another trust path.
        controller.notices_enabled = cfg!(all(target_os = "windows", target_arch = "x86_64"))
            && matches!(controller.state, State::Disabled);
        controller
    }

    fn from_policy(
        publisher: Result<Option<Publisher>, String>,
        installed: InstalledRelease,
        directory: impl FnOnce(&str) -> Result<PathBuf, String>,
        _ctx: &egui::Context,
    ) -> Self {
        // No root means no verified-download storage, runtime or installer worker.
        // The separate public release notice is enabled only by new(), above.
        let publisher = match publisher {
            Ok(Some(publisher)) => publisher,
            Ok(None) => return Self::inactive(State::Disabled),
            Err(_) => return Self::inactive(State::Unavailable),
        };
        let engine = directory(publisher.channel())
            .and_then(|path| relay_updater::Engine::new(publisher, installed, path));
        let Ok(engine) = engine else {
            return Self::inactive(State::Unavailable);
        };
        let worker = Worker::new(engine);
        // Drop the installer of the build now running, even when automatic
        // checks are off; the first check is 30 s away, so they don't collide.
        worker.tidy_in_background();
        Self {
            state: State::Idle,
            worker: Some(worker),
            retry_at: None,
            #[cfg(windows)]
            install: None,
            #[cfg(windows)]
            waiting: None,
            install_error: None,
            install_consent: None,
            download_release: None,
            notices_enabled: false,
            notice_job: None,
            notice: None,
            notice_checked: false,
            notice_failed: false,
            next_check: Instant::now() + Duration::from_secs(30),
            banner_hidden: false,
            last_available: None,
            in_place: false,
            install_when_idle: false,
            auto_postponed: false,
            unsent_draft: false,
            last_input: Instant::now(),
        }
    }

    fn inactive(state: State) -> Self {
        Self {
            state,
            worker: None,
            retry_at: None,
            #[cfg(windows)]
            install: None,
            #[cfg(windows)]
            waiting: None,
            install_error: None,
            install_consent: None,
            download_release: None,
            notices_enabled: false,
            notice_job: None,
            notice: None,
            notice_checked: false,
            notice_failed: false,
            next_check: Instant::now() + Duration::from_secs(30),
            banner_hidden: false,
            last_available: None,
            in_place: false,
            install_when_idle: false,
            auto_postponed: false,
            unsent_draft: false,
            last_input: Instant::now(),
        }
    }

    fn check(&mut self, ctx: &egui::Context) {
        if self
            .retry_at
            .is_some_and(|deadline| Instant::now() < deadline)
        {
            return;
        }
        if self.notices_enabled {
            if self.notice_job.is_some() {
                return;
            }
            let wake = ctx.clone();
            self.notice_failed = false;
            self.next_check = Instant::now() + CHECK_INTERVAL;
            match release_notice::Worker::start(
                env!("CARGO_PKG_VERSION").into(),
                env!("RELAY_BUILD_SEQUENCE").into(),
                true, // This distribution currently publishes Windows previews.
                move || wake.request_repaint(),
            ) {
                Ok(job) => self.notice_job = Some(job),
                Err(_) => {
                    self.notice_failed = true;
                    self.retry_at = Some(Instant::now() + Duration::from_secs(30));
                }
            }
            return;
        }
        let Some(worker) = self.worker.as_mut() else {
            return;
        };
        if worker.running() {
            return;
        }
        let wake = ctx.clone();
        if worker.check(move || wake.request_repaint()).is_ok() {
            self.state = State::Checking;
            self.next_check = Instant::now() + CHECK_INTERVAL;
        } else {
            self.failed();
        }
    }

    fn download(&mut self, ctx: &egui::Context, restart: bool) {
        let State::Available(release) = &self.state else {
            return;
        };
        let approved = (**release).clone();
        self.install_when_idle = false;
        self.install_consent = (restart && in_place_update(&approved))
            .then(|| Box::new(approved.clone()));
        self.install_error = None;
        self.banner_hidden = false;
        let Some(worker) = self.worker.as_mut() else {
            self.install_consent = None;
            return;
        };
        let wake = ctx.clone();
        self.download_release = Some(Box::new(approved.clone()));
        if worker
            .download(approved, move || wake.request_repaint())
            .is_ok()
        {
            self.state = State::Downloading;
        } else {
            self.failed();
        }
    }

    fn failed(&mut self) {
        self.install_consent = None;
        self.download_release = None;
        self.state = State::Failed;
        self.retry_at = Some(Instant::now() + Duration::from_secs(10));
    }

    fn apply(&mut self, result: Result<Outcome, String>) {
        if matches!(self.state, State::Cancelling) {
            self.install_consent = None;
            self.state = self.download_release.take().map_or(State::Idle, State::Available);
            self.retry_at = None;
            return;
        }
        match result {
            Ok(Outcome::Checked(Check::Current)) => self.state = State::Current,
            Ok(Outcome::Checked(Check::Available(release))) => {
                if self.last_available.as_ref() != Some(&release.sequence) {
                    self.banner_hidden = false;
                }
                self.last_available = Some(release.sequence.clone());
                self.in_place = can_update_in_place(&release);
                self.state = State::Available(release)
            }
            Ok(Outcome::Downloaded(ready)) => {
                self.download_release = None;
                if !consent_matches(self.install_consent.as_deref(), ready.release()) {
                    self.install_consent = None;
                }
                self.state = State::Ready(ready);
            }
            Ok(Outcome::Cancelled) => {
                self.install_consent = None;
                self.state = State::Idle;
            }
            Err(_) => {
                self.failed();
                return;
            }
        }
        self.retry_at = None;
    }

    pub(crate) fn preparing_install(&self) -> bool {
        #[cfg(windows)]
        {
            self.install.is_some() || self.waiting.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    fn consent_allowed(&self, in_call: bool, hosting: bool, busy: bool) -> bool {
        self.install_consent.as_deref().is_some_and(|release| {
            install_allowed(in_call, hosting, busy, in_place_update(release))
                && match &self.state {
                    State::Ready(ready) => consent_matches(Some(release), ready.release()),
                    State::Downloading => in_place_update(release),
                    _ => false,
                }
        })
    }

    fn cancel_download(&mut self) {
        self.install_consent = None;
        if let Some(worker) = self.worker.as_mut() { worker.cancel(); }
        self.state = State::Cancelling;
    }

    pub fn tick(
        &mut self,
        ctx: &egui::Context,
        in_call: bool,
        hosting: bool,
        busy: bool,
        automatic_checks: bool,
        #[allow(unused_mut)] mut shutdown: impl FnMut() -> crate::network::ShutdownPoll,
    ) -> bool {
        let now = Instant::now();
        if ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO
            || i.events.iter().any(|e| !matches!(e, egui::Event::WindowFocused(_))))
        {
            self.last_input = now;
        }
        // An automatic restart must never interrupt a locally hosted server.
        // An explicit Update and restart still uses the normal shutdown path.
        if self.install_when_idle && (!automatic_checks || hosting) {
            self.install_consent = None;
            #[cfg(windows)]
            if self.preparing_install() {
                self.cancel_install();
            }
        }
        if automatic_checks && !hosting {
            self.automatic_step(ctx, in_call, busy);
        }
        if let Some(job) = self.notice_job.as_mut() {
            match job.poll() {
                release_notice::Poll::Finished(result) => {
                    self.notice_job = None;
                    self.notice_checked = true;
                    self.notice_failed = result.is_err();
                    if let Ok(notice) = result {
                        if self.notice.as_ref().map(|n| &n.tag) != notice.as_ref().map(|n| &n.tag) {
                            self.banner_hidden = false;
                        }
                        self.notice = notice;
                        self.retry_at = None;
                    } else {
                        self.retry_at = Some(Instant::now() + Duration::from_secs(30));
                    }
                }
                release_notice::Poll::Running => {}
            }
        }
        // A sleeping app needs only one future wakeup, not a status polling loop.
        if automatic_checks && (self.worker.is_some() || self.notices_enabled) {
            let now = Instant::now();
            if now >= self.next_check {
                if in_call
                    || self.preparing_install()
                    || matches!(
                        self.state,
                        State::Downloading | State::Cancelling | State::Ready(_)
                    )
                {
                    self.next_check = now + Duration::from_secs(60);
                } else {
                    self.next_check = now + CHECK_INTERVAL;
                    self.check(ctx);
                }
            }
            ctx.request_repaint_after(self.next_check.saturating_duration_since(now));
        }
        if self.install_consent.is_some() && !self.consent_allowed(in_call, hosting, busy) {
            self.install_consent = None;
            // Relay's own update simply waits and tries again later.
            if !self.install_when_idle {
                self.install_error = Some("Update paused because a call or another operation started. Relay stays open; choose Update and restart when you're ready.".into());
                self.banner_hidden = false;
            }
            #[cfg(windows)]
            self.cancel_install();
            if matches!(self.state, State::Downloading) { self.cancel_download(); }
        }
        if in_call && matches!(self.state, State::Downloading) {
            self.cancel_download();
        }
        let result = self.worker.as_mut().map(Worker::poll);
        match result {
            Some(Poll::Finished(result)) => self.apply(result),
            Some(Poll::Completing) => ctx.request_repaint_after(Duration::from_millis(5)),
            // Running jobs wake the UI when their output is ready; no status polling timer.
            _ => {}
        }
        #[cfg(windows)]
        if matches!(&self.state, State::Ready(ready) if self.updates_in_place(ready.release()))
            && self.consent_allowed(in_call, hosting, busy) && !self.preparing_install()
        {
            let away = now.saturating_duration_since(self.last_input);
            if restart_due(self.install_when_idle, away, self.unsent_draft) {
                self.begin_install(ctx);
            } else {
                ctx.request_repaint_after(IDLE_BEFORE_RESTART.saturating_sub(away).max(Duration::from_secs(1)));
            }
        }
        #[cfg(windows)]
        let consent_allowed = self.consent_allowed(in_call, hosting, busy);
        #[cfg(windows)]
        if let Some(job) = self.install.as_mut() {
            if !consent_allowed {
                job.cancel();
            }
            match job.poll() {
                handoff::Poll::Finished(result) => {
                    self.install = None;
                    match result {
                        Ok(waiting) if consent_allowed => {
                            self.waiting = Some(waiting);
                            ctx.request_repaint();
                        }
                        Ok(_) if self.install_when_idle => {}
                        Ok(_) => self.install_error = Some("Installation cancelled. Relay was left open.".into()),
                        Err(error) => {
                            self.install_consent = None;
                            self.install_error = Some(error);
                        }
                    }
                }
                handoff::Poll::Completing => ctx.request_repaint_after(Duration::from_millis(5)),
                handoff::Poll::Running => {}
            }
        }
        #[cfg(windows)]
        if self.waiting.is_some() {
            if !consent_allowed {
                self.waiting = None; // Dropping the approval cancels the installer.
                if !self.install_when_idle {
                    self.install_error = Some(
                        "Installation stopped because another operation started. Relay was left open."
                            .into(),
                    );
                }
            } else {
                match shutdown() {
                    crate::network::ShutdownPoll::Pending(remaining) => {
                        ctx.request_repaint_after(remaining.min(Duration::from_millis(100)))
                    }
                    crate::network::ShutdownPoll::Finished(result) => {
                        let waiting = self.waiting.take().unwrap();
                        match result.and_then(|_| waiting.commit()) {
                            Ok(()) => {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                return true;
                            }
                            Err(error) => {
                                self.install_consent = None;
                                self.install_error = Some(error);
                            }
                        }
                    }
                }
            }
        }
        #[cfg(not(windows))]
        let _ = shutdown;
        false
    }

    /// Relay's own update step: download, then wait for the person to be away.
    fn automatic_step(&mut self, ctx: &egui::Context, in_call: bool, busy: bool) {
        if self.auto_postponed
            || in_call
            || busy
            || self.install_error.is_some()
            || self.install_consent.is_some()
            || self.preparing_install()
        {
            return;
        }
        match &self.state {
            State::Available(release) if self.updates_in_place(release) => {
                self.download(ctx, true);
                self.install_when_idle = true;
            }
            State::Ready(ready) if self.updates_in_place(ready.release()) => {
                self.install_consent = Some(Box::new(ready.release().clone()));
                self.install_when_idle = true;
            }
            _ => {}
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn postpone(&mut self) {
        self.banner_hidden = true;
        self.auto_postponed = true;
        if self.install_when_idle {
            self.install_consent = None;
        }
    }

    /// The person used the web window.
    pub(crate) fn note_input(&mut self) {
        self.last_input = Instant::now();
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_unsent_draft(&mut self, unsent: bool) {
        self.unsent_draft = unsent;
    }

    fn updates_in_place(&self, release: &Release) -> bool {
        self.in_place && in_place_update(release)
    }

    #[cfg(windows)]
    fn can_hand_off(&self, release: &Release) -> bool {
        match release.handoff.as_deref() {
            Some("wait-parent-v1") => true,
            Some("in-place-v2") => self.in_place,
            _ => false,
        }
    }

    #[cfg(windows)]
    fn approve_install(&mut self, ctx: &egui::Context) {
        let State::Ready(ready) = &self.state else { return; };
        if !self.can_hand_off(ready.release()) { return; }
        self.install_when_idle = false;
        self.install_consent = Some(Box::new(ready.release().clone()));
        self.begin_install(ctx);
    }

    #[cfg(windows)]
    fn begin_install(&mut self, ctx: &egui::Context) {
        if self.preparing_install() { return; }
        let State::Ready(ready) = &self.state else {
            return;
        };
        if !consent_matches(self.install_consent.as_deref(), ready.release()) { return; }
        self.install_error = None;
        match handoff::Job::start((**ready).clone(), ctx) {
            Ok(job) => self.install = Some(job),
            Err(error) => {
                self.install_consent = None;
                self.install_error = Some(error);
            }
        }
    }

    #[cfg(windows)]
    fn cancel_install(&mut self) {
        self.install_consent = None;
        if let Some(job) = &self.install {
            job.cancel();
        }
        self.waiting = None;
    }
}

fn in_place_update(release: &Release) -> bool {
    cfg!(windows) && release.handoff.as_deref() == Some("in-place-v2")
}

fn can_update_in_place(release: &Release) -> bool {
    #[cfg(windows)]
    {
        in_place_update(release) && relay_updater::handoff::updates_in_place(release)
    }
    #[cfg(not(windows))]
    {
        let _ = release;
        false
    }
}

/// A chosen update installs at once; Relay's own update waits until the person
/// has been away for a while and has no unsent message.
fn restart_due(install_when_idle: bool, away: Duration, unsent_draft: bool) -> bool {
    !install_when_idle || (away >= IDLE_BEFORE_RESTART && !unsent_draft)
}

fn consent_matches(consent: Option<&Release>, ready: &Release) -> bool {
    consent.is_some_and(|consent| consent == ready)
}

pub(crate) fn install_allowed(in_call: bool, hosting: bool, busy: bool, in_place: bool) -> bool {
    !in_call && !busy && (!hosting || in_place)
}

fn download_progress_label(
    snapshot: Option<(relay_updater::DownloadProgress, Duration)>,
) -> (f32, String) {
    use relay_updater::DownloadPhase;
    let Some((progress, quiet)) = snapshot else {
        return (0.0, "Preparing download…".into());
    };
    let fraction = if progress.total == 0 { 0.0 } else {
        (progress.received as f64 / progress.total as f64).clamp(0.0, 1.0) as f32
    };
    let label = match progress.phase {
        DownloadPhase::Preparing => "Checking update information…".into(),
        DownloadPhase::Verifying => "Checking downloaded file…".into(),
        DownloadPhase::Downloading => {
            let counts = format!("{:.0}% · {:.1} / {:.1} MB", (fraction * 100.0).floor(),
                progress.received as f64 / 1_000_000.0, progress.total as f64 / 1_000_000.0);
            if quiet >= Duration::from_secs(10) {
                format!("{counts} · Waiting for data…")
            } else { counts }
        }
    };
    (fraction, label)
}

fn update_directory(channel: &str, profile: Option<PathBuf>) -> Result<PathBuf, String> {
    // Keep the beta rollback checkpoint in place. Stable uses a sibling store
    // so an intentional manual upgrade can leave the beta cache intact.
    let (profile_name, cache_name) = if channel == "stable" {
        (
            crate::data_location::PROFILE_STABLE_UPDATE_CACHE,
            "verified-updates-stable",
        )
    } else {
        (
            crate::data_location::PROFILE_BETA_UPDATE_CACHE,
            "verified-updates",
        )
    };
    if let Some(root) = profile {
        return Ok(root.join(profile_name));
    }
    directories::ProjectDirs::from("org", "Relay", "Relay")
        .map(|dirs| dirs.cache_dir().join(cache_name))
        .ok_or_else(|| "Your update storage folder is unavailable.".into())
}

#[cfg(windows)]
fn show_folder(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("Couldn't open your download folder.".into())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn show_folder(_path: &std::path::Path) -> Result<(), String> {
    Err("This update is for Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_progress_distinguishes_transfer_stall_and_verification() {
        use relay_updater::{DownloadPhase, DownloadProgress};
        let progress = DownloadProgress { phase: DownloadPhase::Downloading, received: 25_000_000, total: 100_000_000 };
        let (fraction, label) = download_progress_label(Some((progress, Duration::ZERO)));
        assert_eq!(fraction, 0.25);
        assert_eq!(label, "25% · 25.0 / 100.0 MB");
        assert!(download_progress_label(Some((progress, Duration::from_secs(10)))).1.contains("Waiting for data"));
        let verifying = DownloadProgress { phase: DownloadPhase::Verifying, received: progress.total, ..progress };
        assert_eq!(download_progress_label(Some((verifying, Duration::ZERO))), (1.0, "Checking downloaded file…".into()));
        assert_eq!(download_progress_label(None).0, 0.0);
    }

    fn v2_release() -> Release {
        Release {
            schema: 1, app_id: "relay".into(), platform: "windows-x64".into(),
            channel: "beta".into(), version: "0.10.1".into(),
            sequence: "20261026080000".into(), installer_target: "fixture.exe".into(),
            installer_sha256: "0".repeat(64), installer_bytes: 123,
            notes: String::new(), handoff: Some("in-place-v2".into()),
        }
    }

    #[test]
    fn automatic_restart_waits_for_two_idle_minutes_and_never_drops_a_draft() {
        let away = IDLE_BEFORE_RESTART;
        assert!(restart_due(false, Duration::ZERO, true), "a chosen restart is immediate");
        assert!(!restart_due(true, away - Duration::from_secs(1), false));
        assert!(!restart_due(true, away, true));
        assert!(restart_due(true, away, false));
    }

    // Settings > Advanced > Updates and GUIDE.md describe this: with automatic checks on,
    // an installed copy updates itself when free; turning them off leaves it to the person.
    #[test]
    fn automatic_checks_setting_decides_whether_an_installed_copy_updates_itself() {
        let ctx = egui::Context::default();
        for (automatic_checks, updates_itself) in [(false, false), (true, true)] {
            let mut controller = Controller::inactive(State::Available(Box::new(v2_release())));
            controller.in_place = true;
            controller.next_check = Instant::now() + CHECK_INTERVAL;
            assert!(!controller.tick(&ctx, false, false, false, automatic_checks, || {
                panic!("Nothing was approved for shutdown")
            }));
            assert_eq!(controller.install_when_idle, updates_itself, "automatic checks: {automatic_checks}");
            assert!(matches!(controller.state, State::Available(_)));
        }
        // A portable copy never schedules its own installation.
        let mut portable = Controller::inactive(State::Available(Box::new(v2_release())));
        portable.in_place = false;
        portable.next_check = Instant::now() + CHECK_INTERVAL;
        portable.tick(&ctx, false, false, false, true, || panic!("Nothing was approved"));
        assert!(!portable.install_when_idle && portable.install_consent.is_none());
    }

    #[test]
    fn an_installed_copy_updates_when_free_and_postpone_stops_automatic_updates() {
        let ctx = egui::Context::default();
        let mut controller = Controller::inactive(State::Available(Box::new(v2_release())));
        controller.in_place = true;
        // During a call Relay neither downloads nor asks to install.
        controller.automatic_step(&ctx, true, false);
        assert!(controller.install_consent.is_none() && !controller.install_when_idle);
        controller.automatic_step(&ctx, false, false);
        assert!(controller.install_when_idle, "Relay starts its own update when free");
        controller.postpone();
        assert!(controller.banner_hidden && controller.auto_postponed);
        assert!(controller.install_consent.is_none());
        controller.install_when_idle = false;
        controller.automatic_step(&ctx, false, false);
        assert!(!controller.install_when_idle, "Later holds until Relay starts again");
    }

    #[cfg(feature = "web-ui")]
    #[test]
    fn hosting_blocks_idle_restart_even_after_download_started() {
        let ctx = egui::Context::default();
        let mut c = Controller::inactive(State::Downloading);
        c.install_when_idle = true;
        c.install_consent = Some(Box::new(v2_release()));
        c.tick(&ctx, false, true, false, true, || panic!("hosting"));
        assert!(c.install_consent.is_none());
        c.state = State::Available(Box::new(v2_release()));
        c.in_place = true;
        c.tick(&ctx, false, true, false, true, || panic!("hosting"));
        assert!(c.install_consent.is_none());
        c.web_action(&ctx, "later", false, true, false).unwrap();
        c.tick(&ctx, false, false, false, true, || panic!("postponed"));
        assert!(c.auto_postponed && c.install_consent.is_none());
    }

    #[cfg(all(windows, feature = "web-ui"))]
    #[test]
    fn web_panel_respects_portable_in_place_disabled_and_call_guards() {
        let mut portable = Controller::inactive(State::Available(Box::new(v2_release())));
        portable.in_place = false;
        let actions: Vec<_> = portable
            .web_panel(false, false, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(actions.iter().any(|a| a.id == "download" && a.label == "Download update" && a.enabled));
        assert!(!actions.iter().any(|a| a.id == "update_restart"));

        let mut in_place = Controller::inactive(State::Available(Box::new(v2_release())));
        in_place.in_place = true;
        let in_call_actions: Vec<_> = in_place
            .web_panel(true, true, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(in_call_actions.iter().any(|a| a.id == "update_restart" && !a.enabled));
        let hosting_only_actions: Vec<_> = in_place
            .web_panel(false, true, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(hosting_only_actions.iter().any(|a| a.id == "update_restart" && a.enabled));

        let disabled = Controller::inactive(State::Disabled);
        let disabled_actions: Vec<_> = disabled
            .web_panel(false, false, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(disabled_actions.iter().any(|a| a.id == "check" && !a.enabled));
    }

    #[cfg(windows)]
    #[test]
    fn automatic_install_consent_is_exact_and_call_or_work_cancellation_is_final() {
        let ctx = egui::Context::default();
        let release = v2_release();
        assert!(!consent_matches(None, &release));
        assert!(consent_matches(Some(&release), &release));
        let changed = Release { installer_sha256: "1".repeat(64), ..release.clone() };
        assert!(!consent_matches(Some(&release), &changed));
        let legacy = Release { handoff: Some("wait-parent-v1".into()), ..release.clone() };
        assert!(!in_place_update(&legacy));

        for (in_call, busy) in [(true, false), (false, true)] {
            let mut controller = Controller::inactive(State::Downloading);
            controller.install_consent = Some(Box::new(release.clone()));
            controller.download_release = Some(Box::new(release.clone()));
            assert!(controller.consent_allowed(false, true, false));
            assert!(!controller.tick(&ctx, in_call, true, busy, false, || {
                panic!("A call or pending work must not shut down Relay")
            }));
            assert!(controller.install_consent.is_none());
            assert!(matches!(controller.state, State::Cancelling));
            controller.apply(Ok(Outcome::Cancelled));
            assert!(matches!(controller.state, State::Available(_)));
            assert!(!controller.tick(&ctx, false, true, false, false, || {
                panic!("Ending a call must not revive cancelled consent")
            }));
            assert!(controller.install_consent.is_none());
        }
    }

    #[test]
    fn install_allowed_blocks_calls_work_and_non_in_place_hosting() {
        assert!(install_allowed(false, false, false, false));
        assert!(!install_allowed(true, false, false, true));
        assert!(!install_allowed(false, false, true, true));
        assert!(!install_allowed(false, true, false, false));
        assert!(install_allowed(false, true, false, true));
    }

    #[test]
    fn automatic_check_opt_out_and_call_deferral_start_no_request() {
        let ctx = egui::Context::default();
        let mut controller = Controller::inactive(State::Disabled);
        controller.notices_enabled = true;
        controller.next_check = Instant::now() - Duration::from_secs(1);
        controller.tick(&ctx, false, false, false, false, || {
            panic!("No installation was approved")
        });
        assert!(controller.notice_job.is_none());
        controller.tick(&ctx, true, false, false, true, || {
            panic!("A call must never trigger shutdown")
        });
        assert!(controller.notice_job.is_none());
        assert!(controller.next_check > Instant::now());
    }

    #[test]
    fn periodic_recheck_does_not_redisplay_a_dismissed_signed_release() {
        let mut controller = Controller::inactive(State::Disabled);
        let release = Release {
            schema: 1,
            app_id: "relay".into(),
            platform: "windows-x64".into(),
            channel: "beta".into(),
            version: "0.10.1".into(),
            sequence: "20261026080000".into(),
            installer_target: "fixture.exe".into(),
            installer_sha256: "0".repeat(64),
            installer_bytes: 123,
            notes: String::new(),
            handoff: None,
        };
        controller.apply(Ok(Outcome::Checked(Check::Available(Box::new(
            release.clone(),
        )))));
        controller.banner_hidden = true;
        controller.state = State::Checking;
        controller.apply(Ok(Outcome::Checked(Check::Available(Box::new(
            release.clone(),
        )))));
        assert!(controller.banner_hidden);
        let next = Release {
            sequence: "20261027080000".into(),
            ..release
        };
        controller.apply(Ok(Outcome::Checked(Check::Available(Box::new(next)))));
        assert!(!controller.banner_hidden);
    }

    #[test]
    fn missing_publisher_never_resolves_personal_paths_or_starts_a_worker() {
        let ctx = egui::Context::default();
        let mut controller = Controller::from_policy(
            Ok(None),
            InstalledRelease {
                version: "0.10.0".into(),
                sequence: String::new(),
            },
            |_| panic!("Unconfigured updates may not access storage"),
            &ctx,
        );
        controller.check(&ctx);
        controller.tick(&ctx, false, false, false, false, || {
            panic!("disabled updates must not close the connection")
        });
        assert!(matches!(controller.state, State::Disabled));
        assert!(controller.worker.is_none());
    }

    #[test]
    fn cancellation_intent_discards_late_results_and_failure_has_a_retry_deadline() {
        let mut controller = Controller::inactive(State::Disabled);
        controller.state = State::Cancelling;
        controller.apply(Ok(Outcome::Checked(Check::Current)));
        assert!(matches!(controller.state, State::Idle));
        controller.apply(Err("invalid publisher signature".into()));
        assert!(matches!(controller.state, State::Failed));
        assert!(controller.retry_at.is_some_and(|at| at > Instant::now()));
    }

    #[test]
    fn beta_and_stable_keep_separate_update_caches_in_the_same_profile() {
        let profile = PathBuf::from("fixture-profile");
        let beta = update_directory("beta", Some(profile.clone())).unwrap();
        let stable = update_directory("stable", Some(profile.clone())).unwrap();
        assert_eq!(beta, profile.join("updates"));
        assert_eq!(stable, profile.join("updates-stable"));
    }

    #[test]
    fn invalid_bundled_publisher_cannot_resolve_paths_or_create_an_update_worker() {
        let ctx = egui::Context::default();
        let mut controller = Controller::from_policy(
            Err("Invalid bundled root".into()),
            InstalledRelease {
                version: "0.10.0".into(),
                sequence: String::new(),
            },
            |_| panic!("An invalid publisher may not access personal storage"),
            &ctx,
        );
        controller.check(&ctx);
        controller.tick(&ctx, false, false, false, false, || {
            panic!("No installation is authorized")
        });
        assert!(matches!(controller.state, State::Unavailable));
        assert!(controller.worker.is_none());
    }
}
