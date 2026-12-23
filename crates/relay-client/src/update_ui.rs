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

/// How long an approved restart waits for work that is already running, such
/// as a refresh. The installer waits 30 s for its go-ahead, and closing the
/// connection may take 16 s of them.
const WORK_BUDGET: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
enum Consent {
    Go,
    Wait,
    Stop,
}

/// Whether an approved restart goes on. A call ends it at once; other work
/// only delays it, because most of it is over in a moment.
fn consent_step(allowed: bool, busy: bool, busy_since: &mut Option<Instant>, now: Instant) -> Consent {
    if !allowed {
        return Consent::Stop;
    }
    if !busy {
        *busy_since = None;
        return Consent::Go;
    }
    if now.saturating_duration_since(*busy_since.get_or_insert(now)) < WORK_BUDGET {
        Consent::Wait
    } else {
        Consent::Stop
    }
}

/// Wait before Relay tries a failed check or download again by itself. A
/// laptop that woke up without Wi-Fi should not wait six hours for an update.
fn retry_after(failures: u32) -> Duration {
    Duration::from_secs(match failures {
        0 | 1 => 60,
        2 => 5 * 60,
        3 => 20 * 60,
        _ => 60 * 60,
    })
}

/// What the person can do about a failed check or download.
fn problem_text(error: &str) -> String {
    let error = error.to_ascii_lowercase();
    if error.contains("free space") {
        "There isn't enough free space on this PC for the update. Free up some space, then try again."
    } else if error.contains("could not be saved") || error.contains("close programs using") {
        "Relay couldn't save the update on this PC. Restart the PC, then try again."
    } else if ["stalled", "timed out", "incomplete", "failed to fetch", "transport", "error sending", "request"]
        .iter()
        .any(|part| error.contains(part))
    {
        "Relay couldn't reach the update server. It tries again by itself, and a download goes on from where it stopped."
    } else {
        "Couldn't check or verify the update. Relay tries again by itself."
    }
    .into()
}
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
    Failed(String),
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
    // cancelled operation never resumes installation on its own.
    install_consent: Option<Box<Release>>,
    // The approved restart has not started its installer yet.
    start_when_idle: bool,
    // Since when other work has held the approved restart back.
    busy_since: Option<Instant>,
    download_release: Option<Box<Release>>,
    // GitHub notices never grant download verification or installation permission.
    notices_enabled: bool,
    notice_job: Option<release_notice::Worker>,
    notice: Option<release_notice::Notice>,
    notice_checked: bool,
    notice_failed: bool,
    next_check: Instant,
    // Failures in a row since the last finished check or download.
    failures: u32,
    banner_hidden: bool,
    last_available: Option<String>,
    // This installed copy can take the current release in place (checked once
    // per release); portable or partial copies keep the manual installer path.
    in_place: bool,
    // The person asked for versions that everybody else gets later.
    follow_early: bool,
    // Later or Cancel stops automatic updating until Relay starts again.
    auto_postponed: bool,
}

impl Controller {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut controller = Self::from_policy(
            relay_updater::bundled_publisher(),
            relay_updater::bundled_early_publisher(),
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
        early: Result<Option<Publisher>, String>,
        installed: InstalledRelease,
        directory: impl Fn(&str) -> Result<PathBuf, String>,
        _ctx: &egui::Context,
    ) -> Self {
        // No root means no verified-download storage, runtime or installer worker.
        // The separate public release notice is enabled only by new(), above.
        let publisher = match publisher {
            Ok(Some(publisher)) => publisher,
            Ok(None) => return Self::inactive(State::Disabled),
            Err(_) => return Self::inactive(State::Unavailable),
        };
        let engine = |publisher: Publisher| {
            directory(publisher.channel())
                .and_then(|path| relay_updater::Engine::new(publisher, installed.clone(), path))
        };
        let early = early.ok().flatten().and_then(|early| engine(early).ok());
        let Ok(engine) = engine(publisher) else {
            return Self::inactive(State::Unavailable);
        };
        let worker = Worker::new(engine, early);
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
            start_when_idle: false,
            busy_since: None,
            download_release: None,
            notices_enabled: false,
            notice_job: None,
            notice: None,
            notice_checked: false,
            notice_failed: false,
            next_check: Instant::now() + Duration::from_secs(30),
            failures: 0,
            banner_hidden: false,
            last_available: None,
            in_place: false,
            follow_early: false,
            auto_postponed: false,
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
            start_when_idle: false,
            busy_since: None,
            download_release: None,
            notices_enabled: false,
            notice_job: None,
            notice: None,
            notice_checked: false,
            notice_failed: false,
            next_check: Instant::now() + Duration::from_secs(30),
            failures: 0,
            banner_hidden: false,
            last_available: None,
            in_place: false,
            follow_early: false,
            auto_postponed: false,
        }
    }

    /// "Get new versions early" was turned on or off. What was offered from the
    /// other choice is dropped, and Relay looks again.
    pub(crate) fn set_follow_early(&mut self, on: bool) {
        if self.follow_early == on || self.restarting() || matches!(self.state, State::Cancelling) {
            return;
        }
        let Some(worker) = self.worker.as_mut() else { return };
        if worker.running() {
            // A check ends by itself; the large file is not fetched for nothing.
            if matches!(self.state, State::Downloading) {
                self.cancel_download();
            }
            return;
        }
        worker.follow_early(on);
        self.follow_early = on;
        self.install_consent = None;
        self.install_error = None;
        self.auto_postponed = false;
        if !matches!(self.state, State::Idle) {
            self.next_check = Instant::now() + Duration::from_secs(1);
        }
        self.state = State::Idle;
        self.retry_at = None;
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
            self.failed("");
        }
    }

    fn download(&mut self, ctx: &egui::Context) {
        let State::Available(release) = &self.state else {
            return;
        };
        let approved = (**release).clone();
        self.install_consent = None;
        self.install_error = None;
        self.banner_hidden = false;
        let Some(worker) = self.worker.as_mut() else {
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
            self.failed("");
        }
    }

    fn failed(&mut self, error: &str) {
        self.install_consent = None;
        self.download_release = None;
        self.state = State::Failed(problem_text(error));
        self.failures = self.failures.saturating_add(1);
        let now = Instant::now();
        self.retry_at = Some(now + Duration::from_secs(10));
        // The next check also starts the download again.
        self.next_check = now + retry_after(self.failures);
    }

    fn apply(&mut self, result: Result<Outcome, String>) {
        if matches!(self.state, State::Cancelling) {
            self.install_consent = None;
            self.state = self.download_release.take().map_or(State::Idle, State::Available);
            self.retry_at = None;
            return;
        }
        match result {
            Ok(Outcome::Checked(Check::Current)) => {
                self.failures = 0;
                self.state = State::Current;
            }
            Ok(Outcome::Checked(Check::Available(release))) => {
                if self.last_available.as_ref() != Some(&release.sequence) {
                    self.banner_hidden = false;
                }
                self.last_available = Some(release.sequence.clone());
                self.in_place = can_update_in_place(&release);
                self.state = State::Available(release)
            }
            Ok(Outcome::Downloaded(ready)) => {
                self.failures = 0;
                self.download_release = None;
                self.install_consent = None;
                self.state = State::Ready(ready);
            }
            Ok(Outcome::Cancelled) => {
                self.install_consent = None;
                self.state = State::Idle;
            }
            Err(error) => {
                log_line!("update", "{error}");
                self.failed(&error);
                return;
            }
        }
        self.retry_at = None;
    }

    /// What the window's recovery screen says and offers about updates.
    pub(crate) fn recovery_step(&self) -> crate::page_watch::UpdateStep {
        use crate::page_watch::UpdateStep;
        if self.restarting() {
            return UpdateStep::Working("Preparing the update…".into());
        }
        if let Some(error) = &self.install_error {
            return UpdateStep::Failed(error.clone());
        }
        match &self.state {
            State::Disabled | State::Unavailable => UpdateStep::None,
            State::Idle => UpdateStep::Check,
            State::Current => UpdateStep::Newest,
            State::Checking => UpdateStep::Working("Looking for a newer Relay…".into()),
            State::Available(release) => UpdateStep::Download(release.version.clone()),
            State::Downloading | State::Cancelling => {
                let (_, text) = download_progress_label(self.worker.as_ref().and_then(Worker::download_progress));
                UpdateStep::Working(format!("Fetching the new Relay. {text}"))
            }
            State::Ready(ready) => UpdateStep::Install(ready.release().version.clone()),
            State::Failed(problem) => UpdateStep::Failed(problem.clone()),
        }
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

    /// The person approved a restart, and it is being prepared or waits for
    /// other work to finish.
    fn restarting(&self) -> bool {
        self.preparing_install() || (self.start_when_idle && self.install_consent.is_some())
    }

    fn consent_allowed(&self, in_call: bool, hosting: bool) -> bool {
        self.install_consent.as_deref().is_some_and(|release| {
            install_allowed(in_call, hosting, in_place_update(release))
                && match &self.state {
                    State::Ready(ready) => consent_matches(Some(release), ready.release()),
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
        // Downloading does not touch a server on this PC; only the restart does,
        // and that always waits for the person.
        if automatic_checks {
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
        let step = self.install_consent.is_some().then(|| {
            let allowed = self.consent_allowed(in_call, hosting);
            consent_step(allowed, busy, &mut self.busy_since, Instant::now())
        });
        if step == Some(Consent::Wait) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if step == Some(Consent::Stop) {
            log_line!("update", "the restart was stopped (call: {in_call}, other work: {busy})");
            self.install_consent = None;
            self.install_error = Some("Update paused because a call or another operation started. Relay stays open; choose Restart when you're ready.".into());
            self.banner_hidden = false;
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
        let consent_allowed = self.consent_allowed(in_call, hosting);
        #[cfg(windows)]
        if consent_allowed && self.start_when_idle && step == Some(Consent::Go) {
            self.begin_install(ctx);
        }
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
                self.install_error = Some(
                    "Installation stopped because another operation started. Relay was left open."
                        .into(),
                );
            } else if step == Some(Consent::Go) {
                match shutdown() {
                    crate::network::ShutdownPoll::Pending(remaining) => {
                        ctx.request_repaint_after(remaining.min(Duration::from_millis(100)))
                    }
                    crate::network::ShutdownPoll::Finished(result) => {
                        let waiting = self.waiting.take().unwrap();
                        // Only a server on this PC must really have stopped before
                        // its program is replaced. A far server that does not answer
                        // must never keep this PC from being updated.
                        let result = match result {
                            Err(error) if !hosting => {
                                log_line!("update", "closing the connection: {error}");
                                Ok(())
                            }
                            result => result,
                        };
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

    /// Relay's own update step: only download. A verified file waits for a new click.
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
                self.download(ctx);
            }
            _ => {}
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn postpone(&mut self) {
        self.banner_hidden = true;
        self.auto_postponed = true;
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
        if self.restarting() || !self.can_hand_off(ready.release()) { return; }
        self.install_consent = Some(Box::new(ready.release().clone()));
        self.install_error = None;
        // `tick` starts the installer as soon as no other work is running.
        self.start_when_idle = true;
        self.busy_since = None;
        ctx.request_repaint();
    }

    #[cfg(windows)]
    fn begin_install(&mut self, ctx: &egui::Context) {
        self.start_when_idle = false;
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

fn consent_matches(consent: Option<&Release>, ready: &Release) -> bool {
    consent.is_some_and(|consent| consent == ready)
}

pub(crate) fn install_allowed(in_call: bool, hosting: bool, in_place: bool) -> bool {
    !in_call && (!hosting || in_place)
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
    let (profile_name, cache_name) = match channel {
        "stable" => (
            crate::data_location::PROFILE_STABLE_UPDATE_CACHE,
            "verified-updates-stable",
        ),
        "early" => (
            crate::data_location::PROFILE_EARLY_UPDATE_CACHE,
            "verified-updates-early",
        ),
        _ => (
            crate::data_location::PROFILE_BETA_UPDATE_CACHE,
            "verified-updates",
        ),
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

    #[cfg(feature = "web-ui")]
    #[test]
    fn download_cannot_preapprove_a_restart() {
        let ctx = egui::Context::default();
        let mut c = Controller::inactive(State::Available(Box::new(v2_release())));
        c.in_place = true;
        for action in ["update_restart", "install", "restart_false_fake"] {
            assert!(c.web_action(&ctx, action, false, false).is_err());
        }
        c.web_action(&ctx, "download", false, false).unwrap();
        assert!(c.install_consent.is_none());
        c.auto_postponed = false;
        for automatic in [false, true] {
            assert!(!c.tick(&ctx, false, false, false, automatic, || panic!("unexpected shutdown")));
            assert!(c.install_consent.is_none() && !c.preparing_install());
        }
    }

    #[cfg(feature = "web-ui")]
    #[test]
    fn hosting_and_postponement_never_approve_installation() {
        let ctx = egui::Context::default();
        let mut c = Controller::inactive(State::Downloading);
        c.tick(&ctx, false, true, false, true, || panic!("hosting"));
        assert!(c.install_consent.is_none());
        c.state = State::Available(Box::new(v2_release()));
        c.in_place = true;
        c.tick(&ctx, false, true, false, true, || panic!("hosting"));
        // While hosting Relay may fetch the update, and nothing more than that.
        assert!(c.install_consent.is_none() && !c.preparing_install());
        c.state = State::Available(Box::new(v2_release()));
        c.web_action(&ctx, "later", false, true).unwrap();
        c.tick(&ctx, false, false, false, true, || panic!("postponed"));
        assert!(c.auto_postponed && c.install_consent.is_none());
    }

    #[cfg(all(windows, feature = "web-ui"))]
    #[test]
    fn web_panel_respects_portable_in_place_disabled_and_call_guards() {
        let mut portable = Controller::inactive(State::Available(Box::new(v2_release())));
        portable.in_place = false;
        let actions: Vec<_> = portable
            .web_panel(false, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(actions.iter().any(|a| a.id == "download" && a.label == "Download update" && a.enabled));
        assert!(!actions.iter().any(|a| a.id == "update_restart"));

        let mut in_place = Controller::inactive(State::Available(Box::new(v2_release())));
        in_place.in_place = true;
        let in_call_actions: Vec<_> = in_place
            .web_panel(true, true)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(in_call_actions.iter().any(|a| a.id == "download" && !a.enabled));
        let hosting_only_actions: Vec<_> = in_place
            .web_panel(false, true)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(hosting_only_actions.iter().any(|a| a.id == "download" && a.enabled));

        let disabled = Controller::inactive(State::Disabled);
        let disabled_actions: Vec<_> = disabled
            .web_panel(false, false)
            .sections
            .into_iter()
            .flat_map(|s| s.actions)
            .collect();
        assert!(disabled_actions.iter().any(|a| a.id == "check" && !a.enabled));
    }

    #[cfg(windows)]
    #[test]
    fn explicit_install_consent_is_exact_and_call_or_work_cancellation_is_final() {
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
            assert!(!controller.consent_allowed(false, true));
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

    #[cfg(all(windows, feature = "web-ui"))]
    #[test]
    fn a_click_on_restart_waits_for_running_work_and_then_starts_the_installer_once() {
        let ctx = egui::Context::default();
        // A handoff that needs no installed copy of Relay around the test.
        let release = Release { handoff: Some("wait-parent-v1".into()), ..v2_release() };
        let mut c = Controller::inactive(State::Ready(Box::new(PreparedInstaller::expired(release))));
        let tick = |c: &mut Controller, in_call, busy| {
            assert!(!c.tick(&ctx, in_call, false, busy, false, || panic!("Relay must stay open")));
        };
        let click = |c: &mut Controller, action| c.web_action(&ctx, action, false, false);

        click(&mut c, "install").unwrap();
        for _ in 0..3 {
            tick(&mut c, false, true);
            assert!(c.restarting() && c.install.is_none() && c.install_error.is_none());
        }
        assert!(click(&mut c, "install").is_err(), "one click is enough");
        // The work is over: the installer's own checks run, and refuse this file.
        tick(&mut c, false, false);
        assert!(!c.start_when_idle);
        let until = Instant::now() + Duration::from_secs(20);
        while c.restarting() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
            tick(&mut c, false, false);
        }
        assert!(c.install_error.as_deref().is_some_and(|error| error.contains("expired")), "{:?}", c.install_error);
        assert!(!c.restarting() && c.install_consent.is_none());

        // A call, or the person, stops a restart that waits, for good.
        for call in [true, false] {
            click(&mut c, "install").unwrap();
            assert!(c.restarting() && c.install_error.is_none());
            tick(&mut c, false, true);
            if call { tick(&mut c, true, true) } else { click(&mut c, "cancel_install").unwrap() }
            for _ in 0..3 {
                tick(&mut c, false, false);
                assert!(!c.restarting() && c.install.is_none() && c.install_consent.is_none());
            }
        }
    }

    #[test]
    fn install_allowed_blocks_calls_and_non_in_place_hosting() {
        assert!(install_allowed(false, false, false));
        assert!(!install_allowed(true, false, true));
        assert!(!install_allowed(false, true, false));
        assert!(install_allowed(false, true, true));
    }

    #[test]
    fn short_work_delays_an_approved_restart_and_only_long_work_or_a_call_stops_it() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut since = None;
        assert_eq!(consent_step(true, false, &mut since, at(0)), Consent::Go);
        assert_eq!(consent_step(true, true, &mut since, at(100)), Consent::Wait);
        assert_eq!(consent_step(true, true, &mut since, at(9_000)), Consent::Wait);
        // The work ended: go on, and the next work gets its own time.
        assert_eq!(consent_step(true, false, &mut since, at(9_100)), Consent::Go);
        assert_eq!(consent_step(true, true, &mut since, at(12_000)), Consent::Wait);
        assert_eq!(consent_step(true, true, &mut since, at(22_000)), Consent::Stop);
        // A call never waits, with or without other work.
        assert_eq!(consent_step(false, false, &mut None, at(0)), Consent::Stop);
        assert_eq!(consent_step(false, true, &mut None, at(0)), Consent::Stop);
        // Waiting and closing the connection must fit in the installer's 30 s.
        assert!(WORK_BUDGET + Duration::from_secs(16) < Duration::from_secs(30));
    }

    #[test]
    fn a_failed_update_is_tried_again_soon_and_says_what_is_wrong() {
        let mut controller = Controller::inactive(State::Downloading);
        let mut waits = Vec::new();
        for _ in 0..5 {
            controller.apply(Err("The installer download stalled.".into()));
            waits.push(controller.next_check.saturating_duration_since(Instant::now()).as_secs() / 59);
        }
        assert_eq!(waits, [1, 5, 20, 61, 61]);
        assert!(matches!(&controller.state, State::Failed(text) if text.contains("goes on from where it stopped")));
        controller.apply(Err("There is not enough free space on this PC for the update.".into()));
        assert!(matches!(&controller.state, State::Failed(text) if text.contains("Free up some space")));
        controller.apply(Ok(Outcome::Checked(Check::Current)));
        assert_eq!(controller.failures, 0);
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
        assert!(matches!(controller.state, State::Failed(_)));
        assert!(controller.retry_at.is_some_and(|at| at > Instant::now()));
    }

    #[test]
    fn beta_and_stable_keep_separate_update_caches_in_the_same_profile() {
        let profile = PathBuf::from("fixture-profile");
        let beta = update_directory("beta", Some(profile.clone())).unwrap();
        let stable = update_directory("stable", Some(profile.clone())).unwrap();
        assert_eq!(beta, profile.join("updates"));
        assert_eq!(stable, profile.join("updates-stable"));
        let early = update_directory("early", Some(profile.clone())).unwrap();
        assert_eq!(early, profile.join("updates-early"));
    }

    #[test]
    fn early_versions_wait_for_a_yes_and_a_change_of_mind_drops_the_offer() {
        let ctx = egui::Context::default();
        let folder = tempfile::tempdir().unwrap();
        let mut c = Controller::from_policy(
            relay_updater::bundled_publisher(),
            relay_updater::bundled_early_publisher(),
            InstalledRelease { version: "0.10.0".into(), sequence: "20261009034055".into() },
            |channel| update_directory(channel, Some(folder.path().into())),
            &ctx,
        );
        assert!(!c.follow_early);
        let first_check = c.next_check;
        // The saved choice is applied at start and does not hurry the first check.
        c.set_follow_early(true);
        assert!(c.follow_early && c.next_check == first_check);
        c.state = State::Available(Box::new(Release { channel: "early".into(), ..v2_release() }));
        c.next_check = Instant::now() + CHECK_INTERVAL;
        c.set_follow_early(true);
        assert!(matches!(c.state, State::Available(_)));
        c.set_follow_early(false);
        assert!(!c.follow_early && matches!(c.state, State::Idle));
        assert!(c.next_check <= Instant::now() + Duration::from_secs(1));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn invalid_bundled_publisher_cannot_resolve_paths_or_create_an_update_worker() {
        let ctx = egui::Context::default();
        let mut controller = Controller::from_policy(
            Err("Invalid bundled root".into()),
            Ok(None),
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
