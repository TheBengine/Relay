//! Operator health: the things an owner of an always-on host should watch.
//!
//! The report only reads the data folder (no database lock), so it works both
//! inside the running server (`GET /api/admin/health`) and from the command line
//! next to it (`relay-server --health-report`), for cron jobs and monitors.
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Warn when free space drops below this share of the disk.
const LOW_DISK_RATIO: f64 = 0.10;
/// Keep this many pre-migration snapshots.
pub const KEEP_PRE_MIGRATION: usize = 3;
const SCHEDULE_FILE: &str = "schedule.json";
const UPDATE_FILE: &str = "update-check.json";
const RELEASES_URL: &str = "https://api.github.com/repos/TheBengine/Relay/releases?per_page=10";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn modified(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// Record the automatic-backup schedule so a report can tell when one is late.
pub fn record_schedule(data: &Path, every_hours: u32, keep: u32) -> std::io::Result<()> {
    let dir = crate::auto_backup::directory(data);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join(SCHEDULE_FILE),
        json!({"every_hours": every_hours, "keep": keep}).to_string(),
    )
}

fn newest(dir: &Path, matches: impl Fn(&str) -> bool) -> (usize, Option<u64>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, None);
    };
    let times: Vec<u64> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&matches))
        .filter_map(|e| modified(&e.path()))
        .collect();
    (times.len(), times.into_iter().max())
}

/// Keep only the newest `keep` pre-migration snapshots in `<data>/backups`.
pub fn prune_pre_migration(data: &Path, keep: usize) -> std::io::Result<Vec<PathBuf>> {
    let dir = data.join("backups");
    let mut found: Vec<(u64, PathBuf)> = std::fs::read_dir(&dir)?
        .flatten()
        .filter(|e| {
            e.file_name().to_str().is_some_and(|n| {
                n.starts_with("pre-migration-") && n.ends_with(".sqlite3")
            })
        })
        .map(|e| (modified(&e.path()).unwrap_or(0), e.path()))
        .collect();
    found.sort();
    let excess = found.len().saturating_sub(keep.max(1));
    let removed: Vec<PathBuf> = found.into_iter().take(excess).map(|(_, p)| p).collect();
    for path in &removed {
        std::fs::remove_file(path)?;
    }
    Ok(removed)
}

/// The report. `warnings` is empty when nothing needs the owner's attention.
pub fn report(data: &Path) -> Value {
    let at = now();
    let mut warnings: Vec<String> = Vec::new();

    let disk = match (fs2::available_space(data), fs2::total_space(data)) {
        (Ok(free), Ok(total)) if total > 0 => {
            let ratio = free as f64 / total as f64;
            if ratio < LOW_DISK_RATIO {
                warnings.push(format!(
                    "Disk space is low: {:.0}% free. Free space before the database or backups fill the disk.",
                    ratio * 100.0
                ));
            }
            json!({"free_bytes": free, "total_bytes": total})
        }
        _ => {
            warnings.push("Could not read the disk space of the data folder.".into());
            Value::Null
        }
    };

    let auto_dir = crate::auto_backup::directory(data);
    let schedule: Option<Value> = std::fs::read(auto_dir.join(SCHEDULE_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let every_hours = schedule
        .as_ref()
        .and_then(|s| s["every_hours"].as_u64())
        .filter(|h| *h > 0);
    let (count, last) = newest(&auto_dir, |n| n.starts_with("auto-") && n.ends_with(".sqlite3"));
    let stale = match (every_hours, last) {
        (Some(hours), Some(last)) => at.saturating_sub(last) > hours * 3600 * 2 + 600,
        (Some(hours), None) => {
            // No snapshot yet is only late once the first one was due.
            let started = schedule.as_ref().and(modified(&auto_dir.join(SCHEDULE_FILE)));
            started.is_some_and(|s| at.saturating_sub(s) > hours * 3600 * 2 + 600)
        }
        (None, _) => false,
    };
    if every_hours.is_none() {
        warnings.push("Automatic backups are off. Start the server with --auto-backup-hours.".into());
    } else if stale {
        warnings.push("The newest automatic backup is overdue. Check the server log for 'Automatic backup failed'.".into());
    }

    let (pre_migration, _) = newest(&data.join("backups"), |n| {
        n.starts_with("pre-migration-") && n.ends_with(".sqlite3")
    });

    let update: Value = std::fs::read(data.join(UPDATE_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    if update["available"].as_bool() == Some(true) {
        warnings.push(format!(
            "Relay {} is available (this server runs {}).",
            update["latest"].as_str().unwrap_or("?"),
            env!("CARGO_PKG_VERSION")
        ));
    }

    json!({
        "ok": warnings.is_empty(),
        "checked_at": at,
        "version": env!("CARGO_PKG_VERSION"),
        "disk": disk,
        "auto_backup": {
            "enabled": every_hours.is_some(),
            "every_hours": every_hours,
            "count": count,
            "last_at": last,
            "overdue": stale,
        },
        "pre_migration_backups": pre_migration,
        "update": update,
        "warnings": warnings,
    })
}

/// "0.10.0" or "v0.11.0-preview.20261121.2" -> (0, 11, 0). Pre-release parts are ignored.
fn version_triplet(value: &str) -> Option<(u64, u64, u64)> {
    let core = value.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()?.unwrap_or(0)))
}

/// Newest release version in a GitHub releases listing, drafts skipped.
fn newest_release(releases: &Value) -> Option<String> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"].as_bool() != Some(true))
        .filter_map(|r| r["tag_name"].as_str())
        .filter(|tag| version_triplet(tag).is_some())
        .max_by_key(|tag| version_triplet(tag))
        .map(str::to_owned)
}

/// Opt-in (`RELAY_UPDATE_CHECK=1`): once a day, ask GitHub for the newest
/// Relay release and remember the answer for the health report. Sends nothing
/// about this server beyond an ordinary HTTPS request.
pub fn spawn_update_check(data: PathBuf) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("relay-server-update-check")
            .build()
        {
            Ok(client) => client,
            Err(_) => return,
        };
        let mut timer = tokio::time::interval(Duration::from_secs(24 * 3600));
        loop {
            timer.tick().await;
            let result = async {
                let releases: Value = client
                    .get(RELEASES_URL)
                    .header("Accept", "application/vnd.github+json")
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?
                    .json()
                    .await
                    .ok()?;
                newest_release(&releases)
            }
            .await;
            if let Some(latest) = result {
                let available = version_triplet(&latest) > version_triplet(env!("CARGO_PKG_VERSION"));
                let record = json!({"checked_at": now(), "latest": latest, "available": available});
                if let Err(error) = std::fs::write(data.join(UPDATE_FILE), record.to_string()) {
                    eprintln!("Could not save the update check: {error}");
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_text() {
        assert_eq!(version_triplet("v0.10.0-preview.20261121.2"), Some((0, 10, 0)));
        assert!(version_triplet("0.11.0") > version_triplet("0.10.0"));
        assert!(version_triplet("v1.0.0") > version_triplet("v0.10.0-preview.20261121.2"));
        assert_eq!(version_triplet("nightly"), None);
        let releases = serde_json::json!([
            {"tag_name": "v0.9.0"},
            {"tag_name": "v0.11.0", "draft": true},
            {"tag_name": "v0.10.2-preview.1"},
            {"tag_name": "latest-build"}
        ]);
        assert_eq!(newest_release(&releases).as_deref(), Some("v0.10.2-preview.1"));
    }

    #[test]
    fn pre_migration_snapshots_keep_the_newest_three() {
        let data = tempfile::tempdir().unwrap();
        let dir = data.path().join("backups");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..5u64 {
            let path = dir.join(format!("pre-migration-{i}.sqlite3"));
            std::fs::write(&path, b"x").unwrap();
            let time = std::fs::FileTimes::new()
                .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 + i));
            std::fs::File::options().write(true).open(&path).unwrap().set_times(time).unwrap();
        }
        std::fs::write(dir.join("manual.sqlite3"), b"x").unwrap();
        let removed = prune_pre_migration(data.path(), KEEP_PRE_MIGRATION).unwrap();
        assert_eq!(removed.len(), 2);
        assert!(!dir.join("pre-migration-0.sqlite3").exists());
        assert!(!dir.join("pre-migration-1.sqlite3").exists());
        assert!(dir.join("pre-migration-4.sqlite3").exists());
        assert!(dir.join("manual.sqlite3").exists());
    }

    #[test]
    fn report_warns_about_missing_and_overdue_backups() {
        let data = tempfile::tempdir().unwrap();
        let first = report(data.path());
        assert_eq!(first["auto_backup"]["enabled"], false);
        assert!(first["warnings"].to_string().contains("Automatic backups are off"));
        assert!(first["disk"]["total_bytes"].as_u64().unwrap() > 0);

        record_schedule(data.path(), 1, 5).unwrap();
        let dir = crate::auto_backup::directory(data.path());
        let old = dir.join("auto-20200101T000000Z.sqlite3");
        std::fs::write(&old, b"x").unwrap();
        let time = std::fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_577_836_800));
        std::fs::File::options().write(true).open(&old).unwrap().set_times(time).unwrap();
        let overdue = report(data.path());
        assert_eq!(overdue["auto_backup"]["enabled"], true);
        assert_eq!(overdue["auto_backup"]["overdue"], true);
        assert_eq!(overdue["ok"], false);

        std::fs::write(dir.join("auto-20990101T000000Z.sqlite3"), b"x").unwrap();
        let fresh = report(data.path());
        assert_eq!(fresh["auto_backup"]["overdue"], false);
        assert_eq!(fresh["auto_backup"]["count"], 2);
    }

    #[tokio::test]
    async fn only_the_owner_sees_the_report() {
        use crate::tests::{new_invite, request, signup};
        let temp = tempfile::tempdir().unwrap();
        let app = crate::router(crate::AppState::open(temp.path(), "ops", 0).unwrap());
        let admin = signup(&app, "Admin", "").await;
        let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
        let (status, body) =
            request(&app, "GET", "/api/admin/health", Some(&admin.token), Value::Null).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        assert!(body["disk"]["free_bytes"].as_u64().is_some());
        let (status, _) =
            request(&app, "GET", "/api/admin/health", Some(&member.token), Value::Null).await;
        assert_eq!(status, axum::http::StatusCode::FORBIDDEN);
        let (status, _) = request(&app, "GET", "/api/admin/health", None, Value::Null).await;
        assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
    }
}
