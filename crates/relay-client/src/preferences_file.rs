//! `preferences.json` for the new window, stored the way the classic window
//! stores it: protected with Windows' own key store (`RLYPREF1` + DPAPI).
//! Older versions left plain JSON, which is still read.
//!
//! Reading the file as plain JSON (as the new window did in 2.0.0) sees
//! nothing in a protected file: the "classic interface" choice, saved servers
//! and sound settings were all missed, and a write replaced the whole file.
use serde_json::{Map, Value};
use std::path::Path;

/// The settings in `path`. `Ok(None)` when there is no file yet; `Err` when
/// a file is there but cannot be read, so callers must not write over it.
pub(crate) fn read(path: &Path) -> Result<Option<Map<String, Value>>, String> {
    let wire = match std::fs::read(path) {
        Ok(wire) => wire,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot read your local preferences.".into()),
    };
    let plain = crate::e2ee::unprotect_local_preferences(&wire)?;
    match serde_json::from_slice::<Value>(&plain) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        _ => Err("Cannot read your local preferences.".into()),
    }
}

/// The settings in `path`, or `None` when there are none or they cannot be
/// read. For readers that fall back to defaults.
pub(crate) fn read_or_none(path: &Path) -> Option<Map<String, Value>> {
    read(path).ok().flatten()
}

/// Save `prefs` to `path`, protected. Outside Windows there is no key store
/// (development and test runs only), so the file stays plain JSON there.
pub(crate) fn write(path: &Path, prefs: &Map<String, Value>) -> Result<(), String> {
    let plain = serde_json::to_vec_pretty(prefs).map_err(|error| error.to_string())?;
    crate::app::preference_writer::commit_with(path, &plain, protect)
}

fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    match crate::e2ee::protect_local_preferences(plain) {
        Ok(wire) => Ok(wire),
        Err(_) if !cfg!(windows) => Ok(plain.to_vec()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_missing_file_is_empty_and_a_plain_file_is_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences.json");
        assert_eq!(read(&path), Ok(None));
        std::fs::write(&path, br#"{"classic_ui": true}"#).unwrap();
        assert_eq!(read_or_none(&path).unwrap()["classic_ui"], json!(true));
    }

    #[test]
    fn an_unreadable_file_is_an_error_not_empty() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences.json");
        std::fs::write(&path, b"RLYPREF1 not a real blob").unwrap();
        assert!(read(&path).is_err());
        assert!(read_or_none(&path).is_none());
    }

    #[test]
    fn what_is_written_reads_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences.json");
        let mut prefs = Map::new();
        prefs.insert("classic_ui".into(), json!(true));
        write(&path, &prefs).unwrap();
        assert_eq!(read(&path), Ok(Some(prefs)));
    }
}
