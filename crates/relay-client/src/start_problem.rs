//! Says what is wrong when Relay cannot start.
//!
//! The shipped program has no console. Before this, several faults ended it
//! without a sign: the person clicked the icon and nothing happened.

use std::sync::atomic::{AtomicBool, Ordering};

static SILENT: AtomicBool = AtomicBool::new(false);

/// Test runs, background runs and helper commands never open a dialog that
/// nobody is there to answer.
pub(crate) fn set_silent(silent: bool) {
    SILENT.store(silent, Ordering::Relaxed);
}

pub(crate) fn silent() -> bool {
    SILENT.load(Ordering::Relaxed)
}

#[cfg(windows)]
fn dialog(
    text: &str,
    style: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE,
) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_SETFOREGROUND},
    };
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Relay"), style | MB_SETFOREGROUND) }
}

/// Relay could not start and ends. Says why.
pub(crate) fn fatal(problem: &str) -> ! {
    log_line!("start", "Relay could not start: {problem}");
    #[cfg(windows)]
    if !silent() {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK};
        let log = crate::client_log::folder()
            .map(|folder| format!("\n\nDetails are in Relay's log:\n{}", folder.join("relay.log").display()))
            .unwrap_or_default();
        dialog(&format!("Relay could not start.\n\n{problem}{log}"), MB_ICONERROR | MB_OK);
    }
    #[cfg(not(windows))]
    eprintln!("{problem}");
    std::process::exit(2)
}

/// Asks a yes or no question. "No" when there is nobody to ask.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn ask(question: &str) -> bool {
    #[cfg(windows)]
    if !silent() {
        use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO};
        return dialog(question, MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2) == IDYES;
    }
    let _ = question;
    false
}
