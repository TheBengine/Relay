//! Saved sign-ins and keys in the desktop's own password store (the Secret
//! Service: GNOME Keyring, KWallet, KeePassXC). It stands where Windows'
//! credential vault stands. Nothing is ever kept in the clear instead: without
//! a store, Relay says so.
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use secret_service::blocking::{Collection, SecretService};
use std::{collections::HashMap, path::PathBuf, sync::Mutex};
use zeroize::Zeroizing;

const MISSING: &str = "Relay needs your desktop's password store to keep keys safe, and found none. Install GNOME Keyring or turn on KWallet, sign in to your PC again and start Relay.";
const LOCKED: &str = "Your desktop's password store is locked. Unlock it and try again.";
const FAULT: &str = "Your desktop's password store could not be used.";

/// Tests keep their entries in a folder instead (`RELAY_DEV_VAULT`). It
/// protects nothing, so a release does not know of it.
fn folder() -> Option<PathBuf> {
    if cfg!(any(debug_assertions, feature = "qa-loopback-identity")) {
        std::env::var_os("RELAY_DEV_VAULT").map(PathBuf::from)
    } else {
        None
    }
}

fn file(folder: PathBuf, target: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    folder.join(format!("{:x}", Sha256::digest(target.as_bytes())))
}

fn attributes(target: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "relay"), ("target", target)])
}

/// Relay asks from several threads; the store answers one at a time.
static ASKING: Mutex<()> = Mutex::new(());

fn with<T>(work: impl FnOnce(&Collection) -> Result<T, String>) -> Result<T, String> {
    let _turn = ASKING.lock().unwrap_or_else(|held| held.into_inner());
    let service = SecretService::connect(secret_service::EncryptionType::Dh).map_err(|error| {
        log_line!("vault", "no password store: {error}");
        MISSING.to_owned()
    })?;
    let collection = match service.get_default_collection() {
        Ok(collection) => collection,
        // A new user has a store without a single box in it.
        Err(secret_service::Error::NoResult) => service.create_collection("Login", "default").map_err(|_| LOCKED)?,
        Err(error) => {
            log_line!("vault", "no password store: {error}");
            return Err(MISSING.into());
        }
    };
    if collection.is_locked().map_err(|_| FAULT)? {
        // The desktop asks the person for the password.
        collection.unlock().map_err(|_| LOCKED)?;
        if collection.is_locked().map_err(|_| FAULT)? {
            return Err(LOCKED.into());
        }
    }
    work(&collection)
}

pub(crate) fn available() -> Result<(), String> {
    if folder().is_some() {
        return Ok(());
    }
    with(|_| Ok(()))
}

pub(crate) fn save(target: &str, _user: &str, bytes: Vec<u8>) -> Result<(), String> {
    let bytes = Zeroizing::new(bytes);
    if let Some(folder) = folder() {
        let path = file(folder, target);
        let temporary = path.with_extension("new");
        return path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&temporary, &*bytes))
            .and_then(|()| std::fs::rename(&temporary, &path))
            .map_err(|error| error.to_string());
    }
    with(|collection| {
        collection
            .create_item("Relay", attributes(target), &bytes, true, "application/octet-stream")
            .map(|_| ())
            .map_err(|error| {
                log_line!("vault", "an entry was not saved: {error}");
                FAULT.to_owned()
            })
    })
}

pub(crate) fn load(target: &str) -> Result<Option<Vec<u8>>, String> {
    if let Some(folder) = folder() {
        return match std::fs::read(file(folder, target)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        };
    }
    with(|collection| {
        let items = collection.search_items(attributes(target)).map_err(|_| FAULT)?;
        let Some(item) = items.first() else {
            return Ok(None);
        };
        item.get_secret().map(Some).map_err(|error| {
            log_line!("vault", "an entry could not be read: {error}");
            FAULT.to_owned()
        })
    })
}

pub(crate) fn forget(target: &str) -> Result<(), String> {
    if let Some(folder) = folder() {
        let _ = std::fs::remove_file(file(folder, target));
        return Ok(());
    }
    with(|collection| {
        for item in collection.search_items(attributes(target)).map_err(|_| FAULT)? {
            item.delete().map_err(|_| FAULT)?;
        }
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Files only this user can read, as Windows' DPAPI makes them

const MARK: &[u8] = b"RLYLNX1\0";
const KEY: &str = "Relay/files/v1";

/// The key for Relay's files. It is made once and lives in the store.
fn key() -> Result<Zeroizing<[u8; 32]>, String> {
    static KNOWN: Mutex<Option<Zeroizing<[u8; 32]>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|held| held.into_inner());
    if let Some(key) = &*known {
        return Ok(key.clone());
    }
    let saved = load(KEY)?.map(Zeroizing::new);
    let key = match saved {
        Some(saved) => Zeroizing::new(<[u8; 32]>::try_from(saved.as_slice()).map_err(|_| FAULT)?),
        None => {
            let mut key = Zeroizing::new([0u8; 32]);
            getrandom::getrandom(&mut *key).map_err(|_| "This PC gave no random numbers.")?;
            save(KEY, "", key.to_vec())?;
            // A key that did not stay would lock every file made with it.
            if load(KEY)?.map(Zeroizing::new).is_none_or(|kept| kept.as_slice() != key.as_slice()) {
                return Err(FAULT.into());
            }
            key
        }
    };
    *known = Some(key.clone());
    Ok(key)
}

/// `binding` names what the file is; it opens only under the same name.
pub(crate) fn protect(bytes: &[u8], binding: &str) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 24];
    getrandom::getrandom(&mut nonce).map_err(|_| "This PC gave no random numbers.")?;
    let sealed = XChaCha20Poly1305::new((&*key()?).into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: bytes, aad: binding.as_bytes() })
        .map_err(|_| "This data could not be protected.")?;
    Ok([MARK, &nonce, &sealed].concat())
}

pub(crate) fn unprotect(bytes: &[u8], binding: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    const OTHER: &str = "This protected data belongs to another user or PC.";
    let rest = bytes.strip_prefix(MARK).ok_or(OTHER)?;
    let (nonce, sealed) = rest.split_at_checked(24).ok_or(OTHER)?;
    XChaCha20Poly1305::new((&*key()?).into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: binding.as_bytes() })
        .map(Zeroizing::new)
        .map_err(|_| OTHER.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a session with a password store: `dbus-run-session` and
    /// `gnome-keyring-daemon --unlock` (see linux/README.md).
    #[test]
    #[ignore = "writes and removes one entry in the desktop's password store"]
    fn an_entry_and_a_file_come_back_from_the_store() {
        let target = format!("Relay/test/{}", uuid::Uuid::new_v4());
        assert_eq!(load(&target), Ok(None));
        save(&target, "", vec![0, 1, 255]).unwrap();
        save(&target, "", vec![0, 2, 255]).unwrap();
        assert_eq!(load(&target), Ok(Some(vec![0, 2, 255])));
        forget(&target).unwrap();
        assert_eq!(load(&target), Ok(None));
        let sealed = protect(b"private", "one").unwrap();
        assert!(!sealed.windows(7).any(|part| part == b"private"));
        assert_eq!(unprotect(&sealed, "one").unwrap().as_slice(), b"private");
        assert!(unprotect(&sealed, "two").is_err());
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(unprotect(&changed, "one").is_err());
    }
}
