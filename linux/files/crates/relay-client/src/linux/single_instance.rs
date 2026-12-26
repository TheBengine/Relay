//! One Relay for each user. A second start hands what it was started with to
//! the first one, over a socket file only this user can open.
use crate::{invitation::Invitation, invitation_launch::Offer};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    os::{
        fd::AsRawFd,
        unix::net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

const INVALID: &str =
    "Relay could not verify the open invitation. Open Relay and paste it in Join with an invitation.";
pub const BUSY: &str = "Relay is busy starting, updating or using another invitation. Check its open window, then try again.";
const LONGEST: u64 = 4352;
const EXCHANGE: Duration = Duration::from_secs(2);

// An invitation now also carries its extra routes; the value is short-lived.
#[allow(clippy::large_enum_variant)]
pub enum Action {
    Activate,
    Open(Invitation),
}

pub struct Incoming {
    pub action: Action,
    reply: mpsc::SyncSender<bool>,
    deadline: Instant,
}
impl Incoming {
    pub fn current(&self) -> bool {
        Instant::now() < self.deadline
    }
    pub fn respond(self, offer: Offer) {
        let _ = self.reply.send(offer == Offer::Accepted);
    }
}

type Wake = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;

pub struct Inbox {
    receiver: mpsc::Receiver<Incoming>,
    wake: Wake,
}
impl Inbox {
    /// `wake` runs for everything that arrives from now on. What came before
    /// waits in `next`, which the window asks as soon as it is there.
    pub fn attach(&self, wake: impl Fn() + Send + Sync + 'static) {
        if let Ok(mut current) = self.wake.lock() {
            *current = Some(Arc::new(wake));
        }
    }
    pub fn next(&self) -> Option<Incoming> {
        self.receiver.try_recv().ok()
    }
}

/// Being the one Relay lasts as long as this. The lock ends with the process,
/// however that ends.
pub struct Owner {
    _lock: File,
    socket: PathBuf,
}
impl Drop for Owner {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

pub enum Start {
    Owner(Owner, Inbox),
    Forwarded,
}

fn folder() -> Result<PathBuf, &'static str> {
    crate::linux::runtime_dir().map_err(|error| {
        log_line!("start", "{error}");
        INVALID
    })
}

fn line(stream: &UnixStream) -> Option<String> {
    let mut text = String::new();
    BufReader::new(stream.take(LONGEST)).read_line(&mut text).ok()?;
    text.ends_with('\n').then(|| text.trim_end().to_owned())
}

/// The process at the other end belongs to this user.
fn peer(stream: &UnixStream) -> Option<i32> {
    let mut found = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: a valid place of this size for the answer.
    let result = unsafe {
        libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut found).cast(), &mut length)
    };
    (result == 0 && found.uid == crate::linux::user() && found.pid > 0).then_some(found.pid)
}

/// What the first Relay does with one visitor. An empty line is a second start,
/// anything else the invitation it was given.
fn receive(stream: UnixStream, sender: &mpsc::Sender<Incoming>, wake: &Wake) {
    let _ = stream.set_read_timeout(Some(EXCHANGE));
    let _ = stream.set_write_timeout(Some(EXCHANGE));
    if peer(&stream).is_none() {
        return;
    }
    let Some(text) = line(&stream) else { return };
    let action = if text.is_empty() {
        Action::Activate
    } else {
        match Invitation::parse(&text) {
            Ok(invitation) if invitation.link() == text => Action::Open(invitation),
            _ => return,
        }
    };
    let (reply, answer) = mpsc::sync_channel(1);
    if sender.send(Incoming { action, reply, deadline: Instant::now() + EXCHANGE }).is_err() {
        return;
    }
    let wake = wake.lock().ok().and_then(|wake| wake.clone());
    if let Some(wake) = wake {
        wake();
    }
    let accepted = answer.recv_timeout(EXCHANGE).unwrap_or(false);
    let _ = (&stream).write_all(if accepted { b"accepted\n" } else { b"busy\n" });
}

/// `None` when nobody answers there.
fn hand_over(socket: &Path, invitation: Option<&Invitation>) -> Option<Result<(), &'static str>> {
    let stream = UnixStream::connect(socket).ok()?;
    let _ = stream.set_read_timeout(Some(EXCHANGE * 2));
    let _ = stream.set_write_timeout(Some(EXCHANGE));
    peer(&stream)?;
    let link = invitation.map(Invitation::link).unwrap_or_default();
    if writeln!(&stream, "{link}").is_err() {
        return Some(Err(BUSY));
    }
    Some(if line(&stream).as_deref() == Some("accepted") { Ok(()) } else { Err(BUSY) })
}

fn elect(folder: &Path, invitation: Option<&Invitation>, show: bool) -> Result<Start, &'static str> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("relay.lock"))
        .map_err(|_| INVALID)?;
    let socket = folder.join("relay.sock");
    if lock.try_lock().is_err() {
        if !show {
            return Ok(Start::Forwarded);
        }
        return hand_over(&socket, invitation).unwrap_or(Err(BUSY)).map(|()| Start::Forwarded);
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).map_err(|_| INVALID)?;
    let (sender, receiver) = mpsc::channel();
    let wake = Wake::default();
    let inbox = Inbox { receiver, wake: wake.clone() };
    std::thread::Builder::new()
        .name("relay-second-start".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                receive(stream, &sender, &wake);
            }
        })
        .map_err(|_| INVALID)?;
    Ok(Start::Owner(Owner { _lock: lock, socket }, inbox))
}

pub fn start(invitation: Option<Invitation>) -> Result<Start, &'static str> {
    elect(&folder()?, invitation.as_ref(), true)
}

/// The start with the PC leaves a Relay that is open as it is.
pub fn start_in_background() -> Result<Start, &'static str> {
    elect(&folder()?, None, false)
}

/// Keeps the invitation out of the arguments of the Relay that stays open.
pub fn open(invitation: Invitation) -> Result<(), &'static str> {
    let socket = folder()?.join("relay.sock");
    let patience = Instant::now() + Duration::from_secs(20);
    let mut started = false;
    loop {
        match hand_over(&socket, Some(&invitation)) {
            Some(Ok(())) => return Ok(()),
            Some(Err(_)) | None if Instant::now() >= patience => return Err(BUSY),
            None if !started => {
                started = true;
                let program = std::env::current_exe().map_err(|_| INVALID)?;
                std::process::Command::new(program)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|_| INVALID)?;
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Ends the Relay that owns this profile but no longer answers. It has to be
/// this program of this user, so nothing else can be ended.
pub fn end_unresponsive() -> Result<(), &'static str> {
    let stream = UnixStream::connect(folder()?.join("relay.sock")).map_err(|_| BUSY)?;
    let pid = peer(&stream).ok_or(BUSY)?;
    let program = |pid: String| std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    let theirs = program(pid.to_string()).ok_or(BUSY)?;
    if Some(theirs) != program("self".into()) || pid as u32 == std::process::id() {
        return Err(BUSY);
    }
    // SAFETY: only sends a signal.
    if unsafe { libc::kill(pid, libc::SIGKILL) } != 0 {
        return Err(BUSY);
    }
    for _ in 0..100 {
        if program(pid.to_string()).is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(BUSY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_is_handed_to_the_first_and_its_end_frees_the_place() {
        let folder = tempfile::tempdir().unwrap();
        let Ok(Start::Owner(owner, inbox)) = elect(folder.path(), None, true) else {
            panic!("the first one owns the place");
        };
        let answers = std::thread::spawn(move || loop {
            if let Some(incoming) = inbox.next() {
                assert!(incoming.current() && matches!(incoming.action, Action::Activate));
                incoming.respond(Offer::Accepted);
                return inbox;
            }
            std::thread::sleep(Duration::from_millis(5));
        });
        assert!(matches!(elect(folder.path(), None, true), Ok(Start::Forwarded)));
        let inbox = answers.join().unwrap();
        assert!(matches!(elect(folder.path(), None, false), Ok(Start::Forwarded)));
        assert!(inbox.next().is_none());
        // Nobody looks at the inbox: the visitor hears that instead of nothing.
        assert!(matches!(elect(folder.path(), None, true), Err(BUSY)));
        drop(owner);
        assert!(matches!(elect(folder.path(), None, true), Ok(Start::Owner(..))));
    }
}
