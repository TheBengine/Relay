//! Files over a slow connection. A 9 MB file needs two and a half minutes at
//! 0.5 Mbit/s, so what ends a transfer is time without progress, never the
//! whole time.
use super::*;
use std::io::Read;

/// How long an upload may take no more bytes before it counts as stopped.
const STILL: Duration = Duration::from_secs(60);
/// How long the server's answer may take once every byte is handed over. The
/// last ones then still wait in the network helper, up to 10 MB of them. A
/// server that gets nothing for a minute answers by itself, and a connection
/// that breaks ends the request at once.
const ANSWER: Duration = Duration::from_secs(600);
/// What the page's request gets on top of the core's own limits.
#[cfg(feature = "web-ui")]
pub(crate) const PAGE_WAITS: Duration = Duration::from_secs(660);

pub(super) const UPLOAD_STOPPED: &str = "The file was not sent, because the connection to this server stood still for too long. Check the connection and send the file again.";
pub(super) const UPLOAD_GIVEN_UP: &str = "The file was not sent. The connection is slow, and the server stopped waiting for the file. A server with Relay 2.1.5 or older waits only 30 seconds, so it needs an update.";
pub(super) const UPLOAD_LEFT: &str = "The file was not sent, because Relay went to another server before it had arrived. Stay on the server until the file is sent.";
pub(super) const DOWNLOAD_STOPPED: &str = "The file did not arrive, because the connection to this server broke or stood still for too long. Check the connection and try again.";
pub(super) const DOWNLOAD_LEFT: &str = "The file did not arrive, because Relay went to another server first. Open the file again.";

/// How far an upload has come, as its reader tells it.
pub(super) struct Moved(std::sync::Mutex<(Instant, bool)>);

impl Moved {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self(std::sync::Mutex::new((Instant::now(), false))))
    }
    pub(super) fn tell(&self, whole: bool) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = (Instant::now(), whole);
    }
    fn stopped(&self, still: Duration, answer: Duration) -> bool {
        let (at, whole) = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        at.elapsed() >= if whole { answer } else { still }
    }
}

/// Runs `send` on its own thread, since a blocking request cannot be stopped
/// from outside. Gives up when it stands still or `cancelled` says so; what
/// `send` keeps, such as its place among the transfers, stays until it ends.
pub(super) fn while_it_moves<T: Send + 'static>(
    moved: &Moved,
    cancelled: impl Fn() -> bool,
    send: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    watch(moved, STILL, ANSWER, cancelled, send)
}

fn watch<T: Send + 'static>(
    moved: &Moved,
    still: Duration,
    answer: Duration,
    cancelled: impl Fn() -> bool,
    send: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (done, ended) = mpsc::channel();
    std::thread::Builder::new()
        .name("relay-upload-request".into())
        .spawn(move || {
            let _ = done.send(send());
        })
        .map_err(|error| format!("Cannot start the upload: {error}"))?;
    loop {
        match ended.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(UPLOAD_STOPPED.into()),
            Err(mpsc::RecvTimeoutError::Timeout) if cancelled() => {
                return Err("Upload cancelled.".into())
            }
            Err(mpsc::RecvTimeoutError::Timeout) if moved.stopped(still, answer) => {
                return Err(UPLOAD_STOPPED.into())
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// An older server gives up after 30 seconds (408), and so does the network
/// helper beside it (502). Neither says what that means for the file.
pub(super) fn gave_up(status: reqwest::StatusCode, took: Duration) -> bool {
    took >= Duration::from_secs(25) && matches!(status.as_u16(), 408 | 502 | 504)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_standing_still_ends_an_upload() {
        let (still, answer) = (Duration::from_millis(400), Duration::from_millis(1_200));
        let run = |steps: u32, whole: bool, last: u64| {
            let moved = Moved::new();
            let told = moved.clone();
            watch(&moved, still, answer, || false, move || {
                for _ in 0..steps {
                    std::thread::sleep(Duration::from_millis(100));
                    told.tell(false);
                }
                told.tell(whole);
                std::thread::sleep(Duration::from_millis(last));
                Ok("sent")
            })
        };
        assert_eq!(run(8, true, 0), Ok("sent"), "slow, but it moves");
        assert_eq!(run(0, true, 700), Ok("sent"), "the answer may take longer");
        assert_eq!(run(0, false, 2_000), Err(UPLOAD_STOPPED.into()));
        assert_eq!(run(0, true, 3_000), Err(UPLOAD_STOPPED.into()));
        let began = Instant::now();
        let left = watch(&Moved::new(), still, answer, || true, || {
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        });
        assert_eq!(left, Err("Upload cancelled.".into()));
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_download_may_take_longer_than_the_limit_for_a_pause() {
        use std::io::Write as _;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for pause in [200, 5_000] {
                let (mut to, _) = listener.accept().unwrap();
                let _ = to.read(&mut [0; 1024]);
                let _ = to.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n");
                for _ in 0..10 {
                    std::thread::sleep(Duration::from_millis(pause));
                    let _ = to.write_all(b"x");
                }
            }
        });
        let http = Client::builder().no_proxy().timeout(Duration::from_secs(1)).build().unwrap();
        let mut steps = 0;
        let mut get = || {
            let response = http.get(format!("http://{address}/")).send().unwrap();
            read_moving(response, 100, || { steps += 1; true })
        };
        assert_eq!(get().map(|bytes| bytes.len()), Ok(10));
        assert_eq!(get(), Err(DOWNLOAD_STOPPED.into()));
        assert!(steps > 1);
    }
}

/// Reads at most `limit` + 1 bytes. `step` is called for every part that
/// arrives; `false` stops. The client's limit counts for each pause.
pub(super) fn read_moving(
    mut from: impl Read,
    limit: usize,
    mut step: impl FnMut() -> bool,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    while bytes.len() <= limit {
        let count = from.read(&mut buffer).map_err(|_| DOWNLOAD_STOPPED.to_string())?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..count]);
        if !step() {
            return Err(DOWNLOAD_LEFT.into());
        }
    }
    Ok(bytes)
}
