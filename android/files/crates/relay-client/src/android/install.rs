//! Hands a new version that was downloaded and checked to Android. The app
//! (`Installer.kt`) asks for what it needs, and Android replaces Relay only with
//! a package signed by the same key. When that works, this process ends.
use eframe::egui;
use relay_updater::PreparedInstaller;
use serde_json::json;
use std::sync::mpsc;

pub(crate) struct Job(mpsc::Receiver<Result<(), String>>);

impl Job {
    /// A second one ends the first: the person may have left Android's question.
    pub(crate) fn start(ready: PreparedInstaller, ctx: &egui::Context) -> Self {
        let (sender, answer) = mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            if sender.send(install(&ready)).is_ok() {
                wake.request_repaint();
            }
        });
        Self(answer)
    }

    pub(crate) fn poll(&self) -> Option<Result<(), String>> {
        match self.0.try_recv() {
            Err(mpsc::TryRecvError::Empty) => None,
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(FAILED.into())),
        }
    }
}

const FAILED: &str = "Android could not install the update. Try again.";

fn install(ready: &PreparedInstaller) -> Result<(), String> {
    ready.revalidate().inspect_err(|error| log_line!("update", "{error}"))
        .map_err(|_| "The downloaded update can no longer be used. Close Relay, open it and download it again.")?;
    let release = ready.release();
    log_line!("update", "Android is asked to install Relay {} ({})", release.version, release.sequence);
    let answer = phone::ask("install", json!({ "path": ready.path(), "bytes": release.installer_bytes })).ok_or(FAILED)?;
    match answer["problem"].as_str() {
        Some(problem) => {
            log_line!("update", "not installed: {problem}");
            Err(problem.into())
        }
        None => Ok(()),
    }
}
