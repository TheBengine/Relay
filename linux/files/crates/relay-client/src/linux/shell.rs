//! The window program (`linux/window`, Electron) that Relay starts, and the
//! socket between the two: one JSON message per line in both directions.
use std::{
    io::{BufRead, BufReader, Write},
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::{net::UnixStream, process::CommandExt},
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex},
};

/// The window program lies in a folder beside Relay.
pub(crate) fn program() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.parent()?.join("window/relay-window");
    program.is_file().then_some(program)
}

/// The other end's place for the socket, right after the standard three.
const FILE: i32 = 3;

fn spawn(first: &serde_json::Value) -> Result<(Child, UnixStream), String> {
    let program = program().ok_or("Its window program is missing. Install Relay again.")?;
    let (mut ours, theirs) = UnixStream::pair().map_err(|error| error.to_string())?;
    let theirs = OwnedFd::from(theirs);
    let given = theirs.as_raw_fd();
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if cfg!(debug_assertions) || std::env::var_os("RELAY_WINDOW_LOG").is_some() {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .env_remove("ELECTRON_RUN_AS_NODE")
        .env_remove("NODE_OPTIONS");
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(move || {
            let done = if given == FILE {
                libc::fcntl(given, libc::F_SETFD, 0)
            } else {
                libc::dup2(given, FILE)
            };
            if done < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().map_err(|error| format!("Its window could not be started: {error}"))?;
    drop(theirs);
    writeln!(ours, "{first}").map_err(|error| format!("Its window ended at once: {error}"))?;
    Ok((child, ours))
}

/// The window that is open now, for the parts that only have a word for it.
static OPEN: Mutex<Option<(u64, mpsc::Sender<String>)>> = Mutex::new(None);

/// Says something to the window. False when there is none.
pub(crate) fn tell(message: &serde_json::Value) -> bool {
    OPEN.lock()
        .ok()
        .and_then(|open| open.as_ref().map(|(_, sender)| sender.send(message.to_string()).is_ok()))
        .unwrap_or(false)
}

/// One run of the window program. It ends when this is dropped.
pub(crate) struct Shell {
    number: u64,
    child: Child,
    socket: UnixStream,
}

impl Shell {
    /// Starts the program. `heard` gets each message, and `None` when it ended.
    pub(crate) fn open(
        first: &serde_json::Value,
        heard: impl Fn(Option<serde_json::Value>) + Send + 'static,
    ) -> Result<Self, String> {
        static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let (child, socket) = spawn(first)?;
        let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (sender, waiting) = mpsc::channel::<String>();
        let mut writer = socket.try_clone().map_err(|error| error.to_string())?;
        let reader = socket.try_clone().map_err(|error| error.to_string())?;
        let shell = Self { number, child, socket };
        std::thread::Builder::new()
            .name("relay-window-out".into())
            .spawn(move || {
                for mut message in waiting {
                    message.push('\n');
                    if writer.write_all(message.as_bytes()).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        std::thread::Builder::new()
            .name("relay-window-in".into())
            .spawn(move || {
                for line in BufReader::new(reader).lines() {
                    let Ok(line) = line else { break };
                    if let Ok(message) = serde_json::from_str(&line) {
                        heard(Some(message));
                    }
                }
                heard(None);
            })
            .map_err(|error| error.to_string())?;
        if let Ok(mut open) = OPEN.lock() {
            *open = Some((number, sender));
        }
        Ok(shell)
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if let Ok(mut open) = OPEN.lock() {
            if open.as_ref().is_some_and(|(number, _)| *number == self.number) {
                // What was said last still goes out.
                *open = None;
            }
        }
        // It ends by itself when told to, and also when Relay is gone.
        for _ in 0..40 {
            match self.child.try_wait() {
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                _ => return,
            }
        }
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        for _ in 0..20 {
            match self.child.try_wait() {
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                _ => return,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A question in a dialog of its own, for when there is no window. The answer
/// is the number of the button, or `None` when it could not be asked.
pub(crate) fn dialog(kind: &str, message: &str, buttons: &[&str], default: usize, cancel: usize) -> Option<usize> {
    let first = serde_json::json!({
        "op": "dialog", "kind": kind, "title": "Relay", "message": message,
        "buttons": buttons, "default": default, "cancel": cancel,
    });
    let (mut child, socket) = match spawn(&first) {
        Ok(opened) => opened,
        Err(error) => {
            log_line!("window", "a dialog could not be shown: {error}");
            eprintln!("{message}");
            return None;
        }
    };
    let mut answer = String::new();
    let _ = BufReader::new(&socket).read_line(&mut answer);
    drop(socket);
    let _ = child.wait();
    let answer: serde_json::Value = serde_json::from_str(&answer).ok()?;
    usize::try_from(answer.get("button")?.as_u64()?).ok()
}

/// Memory for the pictures of a call. The window program opens it by the path.
pub(crate) struct Memory {
    file: std::fs::File,
    data: *mut u8,
    size: usize,
}

impl Memory {
    pub(crate) fn new(size: usize) -> Result<Self, String> {
        use std::os::fd::FromRawFd;
        let fault = |what: &str| format!("{what}: {}", std::io::Error::last_os_error());
        // SAFETY: a new file without a name, owned by `file` from here on.
        let file = unsafe {
            let file = libc::memfd_create(c"relay-picture".as_ptr(), libc::MFD_CLOEXEC);
            if file < 0 {
                return Err(fault("cannot make memory for pictures"));
            }
            std::fs::File::from_raw_fd(file)
        };
        file.set_len(size as u64).map_err(|error| error.to_string())?;
        // SAFETY: the file has this size and stays as large as it is.
        let data = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if data == libc::MAP_FAILED {
            return Err(fault("cannot use memory for pictures"));
        }
        Ok(Self { file, data: data.cast(), size })
    }

    pub(crate) fn place(&self) -> String {
        format!("/proc/{}/fd/{}", std::process::id(), self.file.as_raw_fd())
    }

    pub(crate) fn fill(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > self.size {
            return Err(format!("a picture of {} bytes in room for {}", bytes.len(), self.size));
        }
        // SAFETY: `data` has `size` bytes, and the other side only reads.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.data, bytes.len()) };
        Ok(())
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: made with the same size in `new`.
        unsafe { libc::munmap(self.data.cast(), self.size) };
    }
}

