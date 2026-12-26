//! Saved sign-ins and keys, where Windows has its credential vault. Each is a
//! file in the app's own folder, locked with a key that itself is locked by
//! the phone's key store and never leaves the phone in the clear.
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use zeroize::Zeroizing;

const MISSING: &str = "Relay could not open this phone's key store. Restart the phone and try again.";
const FAULT: &str = "Relay's saved sign-ins could not be used.";
const OTHER: &str = "This protected data belongs to another phone.";
const MARK: &[u8] = b"RLYAND1\0";

/// Relay asks from several threads; a save must be whole before the next read.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cipher() -> Result<XChaCha20Poly1305, String> {
    let key = super::android::MASTER_KEY.get().ok_or(MISSING)?;
    Ok(XChaCha20Poly1305::new((&**key).into()))
}

fn file(target: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or(FAULT)?;
    Ok(PathBuf::from(home).join("vault").join(format!("{:x}", Sha256::digest(target.as_bytes()))))
}

pub(crate) fn available() -> Result<(), String> {
    cipher().map(drop)
}

pub(crate) fn save(target: &str, _user: &str, bytes: Vec<u8>) -> Result<(), String> {
    let bytes = Zeroizing::new(bytes);
    let sealed = protect(&bytes, &format!("vault/{target}"))?;
    let path = file(target)?;
    let _turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let folder = path.parent().unwrap_or(&path);
        std::fs::create_dir_all(folder)?;
        let temporary = path.with_extension("new");
        let mut new = std::fs::File::create(&temporary)?;
        new.write_all(&sealed)?;
        // A phone can lose its battery at any moment.
        new.sync_all()?;
        std::fs::rename(&temporary, &path)?;
        std::fs::File::open(folder)?.sync_all()
    };
    write().map_err(|error| {
        log_line!("vault", "an entry was not saved: {error}");
        FAULT.to_owned()
    })
}

pub(crate) fn load(target: &str) -> Result<Option<Vec<u8>>, String> {
    let path = file(target)?;
    let _turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
    match std::fs::read(path) {
        Ok(sealed) => unprotect(&sealed, &format!("vault/{target}")).map(|bytes| Some(bytes.to_vec())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            log_line!("vault", "an entry could not be read: {error}");
            Err(FAULT.into())
        }
    }
}

pub(crate) fn forget(target: &str) -> Result<(), String> {
    let path = file(target)?;
    let _turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(FAULT.into()),
        _ => Ok(()),
    }
}

/// `binding` names what the data is; it opens only under the same name.
pub(crate) fn protect(bytes: &[u8], binding: &str) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 24];
    getrandom::getrandom(&mut nonce).map_err(|_| "This phone gave no random numbers.")?;
    let sealed = cipher()?
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: bytes, aad: binding.as_bytes() })
        .map_err(|_| "This data could not be protected.")?;
    Ok([MARK, &nonce, &sealed].concat())
}

pub(crate) fn unprotect(bytes: &[u8], binding: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    let rest = bytes.strip_prefix(MARK).ok_or(OTHER)?;
    let (nonce, sealed) = rest.split_at_checked(24).ok_or(OTHER)?;
    cipher()?
        .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: binding.as_bytes() })
        .map(Zeroizing::new)
        .map_err(|_| OTHER.into())
}
