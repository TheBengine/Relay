//! Scheduled backups for an always-on host.
//!
//! Off unless `--auto-backup-hours` is given. Each run writes one verified SQLite
//! snapshot to `<data>/backups/auto/` and keeps only the newest `keep` snapshots
//! there. Manual and pre-migration backups in `<data>/backups/` are never touched.
//! Attachments are stored in the database, so a snapshot includes them.
use crate::AppState;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub const AUTO_DIR: &str = "auto";
const PREFIX: &str = "auto-";
const SUFFIX: &str = ".sqlite3";

pub fn directory(data: &Path) -> PathBuf {
    data.join("backups").join(AUTO_DIR)
}

/// File name for a snapshot taken at `at`. Names sort in time order.
fn file_name(at: chrono::DateTime<chrono::Utc>) -> String {
    format!("{PREFIX}{}{SUFFIX}", at.format("%Y%m%dT%H%M%SZ"))
}

fn is_auto_backup(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .and_then(|rest| rest.strip_suffix(SUFFIX))
        .is_some_and(|stamp| {
            stamp.len() == 16
                && stamp.as_bytes()[8] == b'T'
                && stamp.ends_with('Z')
                && stamp[..8].bytes().all(|b| b.is_ascii_digit())
                && stamp[9..15].bytes().all(|b| b.is_ascii_digit())
        })
}

/// Take one snapshot now and prune older ones. Returns the new file.
pub fn run_once(
    state: &AppState,
    dir: &Path,
    keep: usize,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let mut destination = dir.join(file_name(chrono::Utc::now()));
    // Two runs in the same second (a manual trigger next to the timer) must not
    // fail on the reserved name; wait for the next second instead.
    if destination.exists() {
        std::thread::sleep(Duration::from_millis(1100));
        destination = dir.join(file_name(chrono::Utc::now()));
    }
    state.backup_to(&destination)?;
    prune(dir, keep)?;
    Ok(destination)
}

/// Keep the newest `keep` automatic snapshots. Other files are left alone.
pub fn prune(dir: &Path, keep: usize) -> std::io::Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter(|entry| entry.file_name().to_str().is_some_and(is_auto_backup))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    let excess = found.len().saturating_sub(keep.max(1));
    let removed: Vec<PathBuf> = found.into_iter().take(excess).collect();
    for path in &removed {
        std::fs::remove_file(path)?;
    }
    Ok(removed)
}

/// Run a snapshot every `every`, the first one after one full interval.
/// Failures are logged and retried at the next interval; the server keeps running.
pub fn spawn(state: AppState, data: PathBuf, every: Duration, keep: usize) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let dir = directory(&data);
        let mut timer = tokio::time::interval_at(tokio::time::Instant::now() + every, every);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            timer.tick().await;
            let state = state.clone();
            let dir = dir.clone();
            let result = tokio::task::spawn_blocking(move || {
                run_once(&state, &dir, keep).map_err(|error| error.to_string())
            })
            .await;
            match result {
                Ok(Ok(path)) => println!("Automatic backup verified: {}", path.display()),
                Ok(Err(error)) => eprintln!("Automatic backup failed: {error}"),
                Err(error) => eprintln!("Automatic backup task failed: {error}"),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_in_time_order_and_are_recognised() {
        use chrono::TimeZone;
        let early = file_name(chrono::Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap());
        let late = file_name(chrono::Utc.with_ymd_and_hms(2026, 11, 2, 3, 4, 5).unwrap());
        assert_eq!(early, "auto-20260102T030405Z.sqlite3");
        assert!(early < late);
        assert!(is_auto_backup(&early));
        assert!(!is_auto_backup("auto-latest.sqlite3"));
        assert!(!is_auto_backup("3f1c0a9e-0000-4000-8000-000000000000.sqlite3"));
        assert!(!is_auto_backup("auto-20260102T030405Z.sqlite3.tmp"));
    }

    #[test]
    fn prune_keeps_newest_and_ignores_other_files() {
        let dir = tempfile::tempdir().unwrap();
        for day in 1..=5 {
            std::fs::write(dir.path().join(format!("auto-202601{day:02}T000000Z.sqlite3")), b"x").unwrap();
        }
        std::fs::write(dir.path().join("keep-me.sqlite3"), b"x").unwrap();
        let removed = prune(dir.path(), 2).unwrap();
        assert_eq!(removed.len(), 3);
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            ["auto-20260104T000000Z.sqlite3", "auto-20260105T000000Z.sqlite3", "keep-me.sqlite3"]
        );
    }

    #[test]
    fn prune_never_removes_the_last_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("auto-20260101T000000Z.sqlite3"), b"x").unwrap();
        assert!(prune(dir.path(), 0).unwrap().is_empty());
    }

    #[test]
    fn run_once_writes_a_verified_snapshot() {
        let data = tempfile::tempdir().unwrap();
        let state = AppState::open_with_config(
            data.path(),
            "Test",
            0,
            crate::ServerConfig::default(),
        )
        .unwrap();
        let dir = directory(data.path());
        let first = run_once(&state, &dir, 1).unwrap();
        assert!(first.exists());
        let second = run_once(&state, &dir, 1).unwrap();
        assert!(second.exists());
        assert_ne!(first, second);
        assert!(!first.exists(), "older snapshot pruned with keep=1");
    }
}
