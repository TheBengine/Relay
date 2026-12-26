//! What Relay asks of the desktop on Linux: the parts that on Windows are
//! Windows' own. Each file stands where its Windows counterpart stands, with
//! the same functions, so the code that calls them is the same.

pub(crate) mod keys;
pub(crate) mod notify;
pub(crate) mod screen;
pub(crate) mod shell;
pub(crate) mod sound;
pub(crate) mod stack;
pub(crate) mod system;
pub(crate) mod tray_host;

use std::path::PathBuf;

pub(crate) fn user() -> u32 {
    // SAFETY: reads a number of this process.
    unsafe { libc::getuid() }
}

/// A folder for sockets that only this user can enter, gone after a restart
/// of the PC.
pub(crate) fn runtime_dir() -> Result<PathBuf, String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir());
    let folder = match base {
        Some(base) => base.join("relay"),
        None => std::env::temp_dir().join(format!("relay-{}", user())),
    };
    match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(format!("Relay cannot make {}: {error}", folder.display())),
    }
    // Somebody else may have made it first, in a folder everybody can write to.
    let found = std::fs::symlink_metadata(&folder).map_err(|error| error.to_string())?;
    if !found.is_dir() || found.uid() != user() || found.mode() & 0o077 != 0 {
        return Err(format!("{} belongs to somebody else.", folder.display()));
    }
    Ok(folder)
}

/// A program of the desktop, started without waiting for it.
pub(crate) fn launch(program: &str, arguments: &[&std::ffi::OsStr]) -> Result<(), String> {
    let mut child = std::process::Command::new(program)
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("{program}: {error}"))?;
    let _ = std::thread::Builder::new().name("relay-launched".into()).spawn(move || {
        if !child.wait().is_ok_and(|status| status.success()) {
            log_line!("desktop", "a program of the desktop said no");
        }
    });
    Ok(())
}

/// Opens an address or a folder with the program the person chose for it.
pub(crate) fn open(target: &std::ffi::OsStr) -> Result<(), String> {
    launch("xdg-open", &[target])
}
