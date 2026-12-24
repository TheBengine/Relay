//! Which of Relay's two windows is shown: the new one, written in Rust
//! (`ui/window`), or the previous one, Fluxer's client in TypeScript.
//!
//! The new one is the standard. A person can go back in the settings, from
//! the icon in the notification area and from the recovery screen. And when
//! the new window does not come up, Relay goes back by itself, because then
//! nothing in the window can be clicked (see [`crate::page_watch`]). It tries
//! the new one again with the next version, or when the person asks. A start
//! that was only cut off, as on a slow PC, is tried again at the next start.
//!
//! Both windows have the same address, browser profile and core, so changing
//! signs nobody out and loses no settings or drafts.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

/// The new window's page inside the interface files. Without it there is only
/// the one in `index.html`.
pub(crate) const PAGE: &str = "index-rust.html";
/// A file of its own: it must be readable when the preferences are not.
const FILE: &str = "window-choice.json";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// The person wants the previous window.
    previous: bool,
    /// The version whose new window did not come up on this PC.
    failed: Option<String>,
    /// How often in a row Relay was ended before the new window was up. A slow
    /// PC does that too, so the first time counts for that start only.
    cut_off: u32,
}

#[derive(Default)]
struct Choice {
    file: Option<PathBuf>,
    /// The interface files hold both windows.
    both: bool,
    /// Gone back for this start only.
    for_now: bool,
    saved: Saved,
}

impl Choice {
    fn open(config: &Path, both: bool) -> Self {
        let file = config.join(FILE);
        let saved = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { file: Some(file), both, for_now: false, saved }
    }

    fn failed(&self) -> bool {
        self.for_now || self.saved.failed.as_deref() == Some(VERSION)
    }

    fn new_window(&self) -> bool {
        self.both && !self.saved.previous && !self.failed()
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let write = || -> std::io::Result<()> {
            let part = file.with_extension("part");
            std::fs::write(&part, serde_json::to_vec(&self.saved)?)?;
            std::fs::rename(&part, file)
        };
        if let Err(error) = write() {
            // It still holds until Relay ends.
            log_line!("window", "the choice of window could not be saved: {error}");
        }
    }

    fn choose(&mut self, new: bool) {
        self.for_now = false;
        self.saved = Saved { previous: !new, ..Saved::default() };
        self.save();
    }

    /// True when there was a new window to go back from.
    fn give_up(&mut self) -> bool {
        if !self.new_window() {
            return false;
        }
        self.saved.failed = Some(VERSION.to_owned());
        self.save();
        true
    }

    fn cut_off(&mut self) -> bool {
        if !self.new_window() {
            return false;
        }
        if self.saved.cut_off > 0 {
            return self.give_up();
        }
        self.saved.cut_off = 1;
        self.for_now = true;
        self.save();
        true
    }

    fn came_up(&mut self) {
        if self.new_window() && self.saved.cut_off > 0 {
            self.saved.cut_off = 0;
            self.save();
        }
    }
}

static CHOICE: RwLock<Choice> = RwLock::new(Choice { file: None, both: false, for_now: false, saved: Saved { previous: false, failed: None, cut_off: 0 } });
type Reload = Box<dyn Fn() + Send>;
static RELOAD: Mutex<Option<Reload>> = Mutex::new(None);

fn read<T>(look: impl FnOnce(&Choice) -> T) -> T {
    look(&CHOICE.read().unwrap_or_else(|held| held.into_inner()))
}

fn change<T>(act: impl FnOnce(&mut Choice) -> T) -> T {
    act(&mut CHOICE.write().unwrap_or_else(|held| held.into_inner()))
}

pub(crate) fn open(config: &Path, both: bool) {
    change(|choice| *choice = Choice::open(config, both));
    if both {
        log_line!("window", "showing the {} window", if new_window() { "new" } else { "previous" });
    }
}

/// What loads the interface again after a change.
pub(crate) fn on_change(reload: Reload) {
    if let Ok(mut current) = RELOAD.lock() {
        *current = Some(reload);
    }
}

/// The new window is shown, or would be at the next loading.
pub(crate) fn new_window() -> bool {
    read(Choice::new_window)
}

/// What the settings show: whether the new window is in use and whether
/// Relay went back by itself. `None` when there is only one window.
pub(crate) fn state() -> Option<(bool, bool)> {
    read(|choice| choice.both.then(|| (choice.new_window(), !choice.saved.previous && choice.failed())))
}

/// The person chose. Loads the interface again.
pub(crate) fn choose(new: bool) {
    log_line!("window", "the person chose the {} window", if new { "new" } else { "previous" });
    change(|choice| choice.choose(new));
    if let Some(reload) = RELOAD.lock().ok().as_ref().and_then(|current| current.as_ref()) {
        reload();
    }
}

/// The new window does not come up. The caller loads the interface again.
pub(crate) fn give_up(why: &str) -> bool {
    went_back(change(Choice::give_up), why)
}

/// Relay was ended before the new window was up. That may be the window, or
/// a slow PC: the previous one is shown now and the new one tried once more
/// at the next start.
pub(crate) fn cut_off(why: &str) -> bool {
    went_back(change(Choice::cut_off), why)
}

/// The interface is on screen.
pub(crate) fn came_up() {
    change(Choice::came_up);
}

fn went_back(gone_back: bool, why: &str) -> bool {
    if gone_back {
        log_line!("window", "going back to the previous window: {why}");
    }
    gone_back
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_window_is_the_standard_where_it_is_in_the_package() {
        let folder = tempfile::tempdir().unwrap();
        assert!(Choice::open(folder.path(), true).new_window());
        assert!(!Choice::open(folder.path(), false).new_window());
        std::fs::write(folder.path().join(FILE), b"\0\0 not json").unwrap();
        assert!(Choice::open(folder.path(), true).new_window());
    }

    #[test]
    fn a_choice_is_kept_and_can_be_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        Choice::open(folder.path(), true).choose(false);
        let mut again = Choice::open(folder.path(), true);
        assert!(!again.new_window() && !again.failed());
        again.choose(true);
        assert!(Choice::open(folder.path(), true).new_window());
    }

    #[test]
    fn a_failed_window_stays_away_until_the_next_version_or_the_person_asks() {
        let folder = tempfile::tempdir().unwrap();
        let mut choice = Choice::open(folder.path(), true);
        assert!(choice.give_up());
        assert!(!choice.give_up());
        let mut again = Choice::open(folder.path(), true);
        assert!(again.failed() && !again.new_window());
        again.choose(true);
        assert!(Choice::open(folder.path(), true).new_window());
        std::fs::write(folder.path().join(FILE), br#"{"failed":"0.0.1"}"#).unwrap();
        assert!(Choice::open(folder.path(), true).new_window());
    }

    #[test]
    fn a_start_that_was_cut_off_counts_once_and_a_second_one_for_the_version() {
        let folder = tempfile::tempdir().unwrap();
        let mut first = Choice::open(folder.path(), true);
        assert!(first.cut_off() && first.failed() && !first.new_window());
        let mut second = Choice::open(folder.path(), true);
        assert!(second.new_window());
        second.came_up();
        assert!(Choice::open(folder.path(), true).cut_off());
        let mut third = Choice::open(folder.path(), true);
        assert!(third.new_window() && third.cut_off());
        assert!(!Choice::open(folder.path(), true).new_window());
    }

    #[test]
    fn it_still_goes_back_when_nothing_can_be_saved() {
        let mut choice = Choice::open(Path::new("/nowhere/at/all"), true);
        assert!(choice.give_up());
        assert!(!choice.new_window());
    }
}
