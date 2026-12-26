//! Start with the PC: a file in the user's autostart folder. As on Windows,
//! only the installed Relay does it, it is on from the start, and the person's
//! "no" is kept over a reinstall.
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

const ERROR: &str = "Starting with your PC could not be changed. Check your desktop's autostart settings.";

struct State {
    program: PathBuf,
    enabled: bool,
    error: Option<String>,
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub fn allowed(personal: bool, installation: &relay_protocol::installation::InstallationState) -> bool {
    use relay_protocol::installation::InstallationState::Ready;
    personal
        && matches!(installation, Ready { record: Some(record) }
        if record.app_id.eq_ignore_ascii_case("3bed570c-afb7-4f36-8a88-8c6f1772d6af"))
}

fn config() -> Result<PathBuf, String> {
    directories::BaseDirs::new().map(|dirs| dirs.config_dir().to_owned()).ok_or_else(|| ERROR.into())
}

/// The program between quotes, as the Desktop Entry rules ask for it.
fn entry(program: &Path) -> Result<String, String> {
    let program = program.to_str().filter(|path| !path.contains(['\n', '\r', '"', '`', '$', '\\', '%'])).ok_or(ERROR)?;
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Relay\nIcon=relay\nTryExec={program}\nExec=\"{program}\" --start-in-tray\nX-GNOME-Autostart-enabled=true\n"
    ))
}

fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(ERROR.into()),
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, text))
        .map_err(|_| ERROR.into())
}

fn wanted(config: &Path) -> Result<bool, String> {
    Ok(read(&config.join("Relay/start-with-pc"))?.is_none_or(|saved| saved.trim() != "no"))
}

fn apply(config: &Path, program: &Path, enabled: bool, save: bool) -> Result<(), String> {
    let place = config.join("autostart/relay.desktop");
    let own = entry(program)?;
    let old = read(&place)?;
    // The desktop's own settings can have turned it off in the file: that is
    // the person's choice as well, and the file is left as it is.
    let ours = |text: &str| text.contains(&format!("TryExec={}\n", program.display()));
    if old.as_deref().is_some_and(|text| !ours(text)) {
        return Err("Another Relay on this PC starts with it. Its setting was kept.".into());
    }
    if enabled && (old.is_none() || save) {
        write(&place, &own)?;
    } else if !enabled && old.is_some() {
        std::fs::remove_file(&place).map_err(|_| ERROR)?;
    }
    if save {
        write(&config.join("Relay/start-with-pc"), if enabled { "yes\n" } else { "no\n" })?;
    }
    Ok(())
}

pub fn initialize(managed_personal_installation: bool) {
    if !managed_personal_installation {
        return;
    }
    let (Ok(program), Ok(config)) = (std::env::current_exe(), config()) else {
        return;
    };
    let wanted = wanted(&config);
    let enabled = wanted.as_ref().copied().unwrap_or(false);
    let error = wanted.and_then(|_| apply(&config, &program, enabled, false)).err();
    let _ = STATE.set(Mutex::new(State { program, enabled, error }));
}

pub fn status() -> Option<(bool, Option<String>)> {
    let state = STATE.get()?.lock().ok()?;
    Some((state.enabled, state.error.clone()))
}

pub fn set_enabled(enabled: bool) {
    let Some(mut state) = STATE.get().and_then(|state| state.lock().ok()) else {
        return;
    };
    state.error = config().and_then(|config| apply(&config, &state.program, enabled, true)).err();
    if state.error.is_none() {
        state.enabled = enabled;
    }
}

pub fn unregister_current() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|_| ERROR)?;
    apply(&config()?, &program, false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_from_the_start_and_a_no_stays() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path();
        let program = Path::new("/opt/relay/relay");
        let place = config.join("autostart/relay.desktop");
        assert_eq!(wanted(config), Ok(true));
        apply(config, program, true, false).unwrap();
        assert!(read(&place).unwrap().unwrap().contains("Exec=\"/opt/relay/relay\" --start-in-tray\n"));
        apply(config, program, false, true).unwrap();
        assert!(!place.exists());
        assert_eq!(wanted(config), Ok(false));
        apply(config, program, true, true).unwrap();
        assert_eq!(wanted(config), Ok(true));
        // Another Relay's file is left alone.
        assert!(apply(config, Path::new("/home/somebody/relay"), false, true).is_err());
        assert!(place.exists());
        assert!(entry(Path::new("/opt/a\"b")).is_err());
    }
}
