//! A folder that stands in for Windows' credential vault and key store in the
//! browser-served developer build (`web-ui-loopback`, never in a release), so
//! saved sign-ins, encryption and restarts can be tried on Linux. It protects
//! nothing, and without `RELAY_DEV_VAULT` it refuses like before.
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const MISSING: &str = "This platform has no protected key store.";

fn file(target: &str) -> Result<PathBuf, String> {
    let root = std::env::var_os("RELAY_DEV_VAULT").ok_or(MISSING)?;
    Ok(PathBuf::from(root).join(format!("{:x}", Sha256::digest(target.as_bytes()))))
}

pub(crate) fn available() -> Result<(), String> {
    file("").map(|_| ())
}

pub(crate) fn save(target: &str, _user: &str, bytes: Vec<u8>) -> Result<(), String> {
    let path = file(target)?;
    let temporary = path.with_extension("new");
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&temporary, bytes))
        .and_then(|()| std::fs::rename(&temporary, &path))
        .map_err(|error| error.to_string())
}

pub(crate) fn load(target: &str) -> Result<Option<Vec<u8>>, String> {
    let Ok(path) = file(target) else {
        return Ok(None);
    };
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn forget(target: &str) -> Result<(), String> {
    if let Ok(path) = file(target) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}
