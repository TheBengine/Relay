//! What Android refuses an app, done another way. Everywhere else these are the
//! plain calls.
use std::{fs, io, path::Path};

/// The folders above a path that Relay can answer for. On Android the app's own
/// folder hangs below links that the system made, and the app may not look at them.
pub(crate) fn parents(path: &Path) -> impl Iterator<Item = &Path> {
    #[cfg(target_os = "android")]
    let own = std::env::var_os("HOME").map(std::path::PathBuf::from);
    path.ancestors().take_while(move |_part| {
        #[cfg(target_os = "android")]
        return own.as_ref().is_none_or(|own| !path.starts_with(own) || _part.starts_with(own));
        #[cfg(not(target_os = "android"))]
        true
    })
}

/// Hold a file for this program alone, until it is closed.
pub(crate) fn try_lock(file: &fs::File) -> io::Result<()> {
    #[cfg(target_os = "android")]
    {
        use std::os::fd::AsRawFd;
        // The standard library has no locks on Android; the system has.
        return match unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        };
    }
    #[cfg(not(target_os = "android"))]
    file.try_lock().map_err(io::Error::from)
}

/// Give a finished file its name, never over another one.
pub(crate) fn hard_link(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "android")]
    {
        // Android refuses hard links. The callers hold the folder's lock.
        if to.symlink_metadata().is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        return fs::copy(from, to)
            .and_then(|_| fs::File::open(to)?.sync_all())
            .inspect_err(|_| drop(fs::remove_file(to)));
    }
    #[cfg(not(target_os = "android"))]
    fs::hard_link(from, to)
}
