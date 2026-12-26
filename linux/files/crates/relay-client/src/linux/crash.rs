//! A fault in native code (a driver, WebRTC) ends the process without a panic.
//! What happened is noted as "module + offset" first; no memory is saved.
use std::{
    fmt::Write as _,
    path::Path,
    sync::atomic::{AtomicI32, Ordering},
};

static FILE: AtomicI32 = AtomicI32::new(-1);

pub(super) fn watch(folder: &Path) {
    use std::os::fd::IntoRawFd;
    // Opened now: opening a file inside a crashed process may not work.
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("crash.log")) else {
        return;
    };
    FILE.store(file.into_raw_fd(), Ordering::Release);
    for signal in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT] {
        // SAFETY: the handler only uses what is allowed inside a signal. It
        // runs once and leaves the end of the process to the system.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = note as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_RESETHAND | libc::SA_ONSTACK;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// Text on the stack: the heap may be what broke.
struct Line {
    bytes: [u8; 512],
    used: usize,
}

impl std::fmt::Write for Line {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let take = text.len().min(self.bytes.len() - self.used);
        self.bytes[self.used..self.used + take].copy_from_slice(&text.as_bytes()[..take]);
        self.used += take;
        Ok(())
    }
}

/// Where the code was, as the processor counts it.
#[cfg(target_arch = "x86_64")]
unsafe fn place(context: *mut libc::c_void) -> usize {
    (*context.cast::<libc::ucontext_t>()).uc_mcontext.gregs[libc::REG_RIP as usize] as usize
}
#[cfg(target_arch = "aarch64")]
unsafe fn place(context: *mut libc::c_void) -> usize {
    (*context.cast::<libc::ucontext_t>()).uc_mcontext.pc as usize
}

unsafe extern "C" fn note(signal: libc::c_int, _: *mut libc::siginfo_t, context: *mut libc::c_void) {
    let file = FILE.swap(-1, Ordering::AcqRel);
    if file >= 0 && !context.is_null() {
        let at = place(context);
        let mut line = Line { bytes: [0; 512], used: 0 };
        let seconds = libc::time(std::ptr::null_mut());
        let _ = write!(line, "{seconds} Relay {} crashed: signal {signal} at ", env!("CARGO_PKG_VERSION"));
        let mut found: libc::Dl_info = std::mem::zeroed();
        if libc::dladdr(at as *const _, &mut found) != 0 && !found.dli_fname.is_null() {
            let name = std::ffi::CStr::from_ptr(found.dli_fname).to_bytes();
            let name = name.rsplit(|byte| *byte == b'/').next().unwrap_or_default();
            for byte in name {
                let _ = line.write_char(if byte.is_ascii_graphic() { char::from(*byte) } else { '?' });
            }
            let _ = writeln!(line, "+{:#x}", at.wrapping_sub(found.dli_fbase as usize));
        } else {
            let _ = writeln!(line, "an address outside every module");
        }
        libc::write(file, line.bytes.as_ptr().cast(), line.used);
    }
    libc::raise(signal);
}
