//! `files.save`: a file from the page onto this PC.
//!
//! Relay's window refuses the browser's own downloads, so Fluxer's "Download"
//! and "Save" buttons hand the finished bytes to Rust instead (attachments
//! are decrypted already, at most 25 MB). Relay asks where to put the file,
//! writes it and tells the page how it went on the `files` topic. The page
//! never names or learns a folder.
use super::*;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// The largest attachment, and a little for a voice message's Ogg pages.
const LARGEST: usize = relay_protocol::MAX_SUPPORTED_UPLOAD_BYTES + 1024 * 1024;

/// How one save ended; `None` when the person closed the dialog.
type Ended = Option<Result<String, String>>;

thread_local! {
    static SAVING: std::cell::RefCell<Vec<mpsc::Receiver<Ended>>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn call(core: &mut Core, id: u64, method: &str, params: &Value) {
    let answer = match method {
        "files.save" => save(core, params),
        _ => Err("Relay does not know this file action."),
    };
    core.deliver(&match answer {
        Ok(()) => json!({"kind": "result", "id": id, "ok": true, "value": {"started": true}}),
        Err(message) => json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": "failed", "message": message}
        }),
    });
}

fn save(core: &mut Core, params: &Value) -> Result<(), &'static str> {
    use base64::Engine as _;
    // The page often knows an attachment only by its number.
    let name = params["attachment"]
        .as_str()
        .and_then(|snowflake| attachment_of(core, snowflake))
        .filter(|(_, attachment)| !media::is_voice(attachment))
        .map(|(_, attachment)| attachment.name);
    let name = safe_name(name.as_deref().or(params["name"].as_str()).unwrap_or_default());
    let data = params["data"].as_str().ok_or("This file has no content.")?;
    if data.len() / 4 * 3 > LARGEST {
        return Err("This file is too large to save from here.");
    }
    let bytes = zeroize::Zeroizing::new(
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| "This file did not arrive whole. Try again.")?,
    );
    let wake = core.repaint_context().clone();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let ended = choose(&name).map(|path| write(&path, &bytes).map(|()| shown_name(&path)));
        let _ = sender.send(ended);
        wake.request_repaint();
    });
    SAVING.with(|saving| saving.borrow_mut().push(receiver));
    Ok(())
}

fn choose(name: &str) -> Option<PathBuf> {
    // The test window has no save dialog.
    #[cfg(feature = "web-ui-loopback")]
    if let Some(folder) = std::env::var_os("RELAY_TEST_SAVE_DIR") {
        return Some(PathBuf::from(folder).join(name));
    }
    let mut dialog = rfd::FileDialog::new().set_title("Save file").set_file_name(name);
    if let Some(extension) = Path::new(name).extension().and_then(|e| e.to_str()) {
        dialog = dialog
            .add_filter(format!("{} file", extension.to_uppercase()), &[extension])
            .add_filter("All files", &["*"]);
    }
    dialog.save_file()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| match error.kind() {
        std::io::ErrorKind::PermissionDenied => {
            "Relay may not write in that folder. Choose another one.".to_owned()
        }
        _ => format!("Relay could not save the file: {error}"),
    })?;
    // As a browser does: Windows asks before it runs a program from someone else.
    #[cfg(windows)]
    {
        let mut mark = path.as_os_str().to_owned();
        mark.push(":Zone.Identifier");
        let _ = std::fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    Ok(())
}

fn shown_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A file name Windows accepts, never a path.
fn safe_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .take(180)
        .collect();
    let name = name.trim().trim_end_matches('.').trim_start_matches('.');
    if name.is_empty() { "file".to_owned() } else { name.to_owned() }
}

/// Tells the page about the saves that ended.
pub(super) fn tick(core: &mut Core) {
    let mut ended = Vec::new();
    SAVING.with(|saving| {
        saving.borrow_mut().retain(|receiver| match receiver.try_recv() {
            Ok(end) => {
                ended.push(end);
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => false,
        })
    });
    for end in ended.into_iter().flatten() {
        let value = match end {
            Ok(name) => json!({"saved": name}),
            Err(error) => json!({"failed": error}),
        };
        core.deliver(&json!({"kind": "event", "topic": "files", "value": value}));
    }
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn a_name_from_the_page_is_never_a_path() {
        assert_eq!(safe_name("holiday.png"), "holiday.png");
        assert_eq!(safe_name(r"..\..\Startup\a.bat"), "_.._Startup_a.bat");
        assert_eq!(safe_name("a.txt:Zone.Identifier"), "a.txt_Zone.Identifier");
        assert_eq!(safe_name(" .. "), "file");
        assert_eq!(safe_name("notes.txt. "), "notes.txt");
    }
}
