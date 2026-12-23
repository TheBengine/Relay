//! One admitted QUIC stream carries one bounded WebRTC UDP allocation.
//! The destination is the host's configured SFU port, never a peer-supplied address.
use crate::host::Body;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{body::Incoming, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use iroh::endpoint::Connection;
use std::{
    collections::{HashSet, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::UdpSocket,
    sync::{mpsc, Notify, Semaphore},
    time::timeout,
};

pub const PATH: &str = "/_relay/media";
/// The server's own video connection, which it offers instead when its video
/// server is not reached through this program (`relay-server`, `rtc_media.rs`).
pub const SERVER_PATH: &str = "/api/rtc/media";
const MAX_PACKET: usize = 1600;
const IDLE: Duration = Duration::from_secs(90);
const WRITE_DEADLINE: Duration = Duration::from_secs(15);
/// Pictures which wait for longer than this are thrown away.
const LONGEST_WAIT: Duration = Duration::from_millis(700);
/// This much may always wait, however slow the connection seems.
const MAY_WAIT: usize = 16 * 1024;
/// The same while whoever shares is told to send less. That takes about a second
/// to help, and leaving out a picture stops all of them until a new key frame.
const LONGEST_WAIT_TOLD: Duration = Duration::from_millis(1500);
/// Packets which wait this long, one after the other for `STANDING`, wait
/// because more comes than goes, not because a picture came in one piece.
const LATE: Duration = Duration::from_millis(150);
const STANDING: Duration = Duration::from_millis(300);
/// The server is told again after this long if that did not help.
const TELL_AGAIN: Duration = Duration::from_secs(1);
/// So many pictures left out are remembered, a minute at least.
const REMEMBERED: usize = 4096;
/// Packets waiting at most, whatever their size.
const MAX_WAITING: usize = 2048;

/// The stream and timestamp of a picture, from the RTP header of its packets,
/// which is not encrypted. Other packets keep the call alive and have none.
type Picture = [u8; 8];

fn picture(packet: &[u8]) -> Option<Picture> {
    let rtp = packet.len() >= 12 && packet[0] >> 6 == 2 && !(64..96).contains(&(packet[1] & 0x7f));
    rtp.then(|| packet[4..12].try_into().unwrap())
}

/// One packet as it goes on the stream.
struct Packet {
    bytes: Vec<u8>,
    picture: Option<Picture>,
    came: Instant,
}

impl Packet {
    fn new(packet: &[u8]) -> Self {
        let mut bytes = Vec::with_capacity(2 + packet.len());
        bytes.extend_from_slice(&(packet.len() as u16).to_be_bytes());
        bytes.extend_from_slice(packet);
        Self { bytes, picture: picture(packet), came: Instant::now() }
    }
}

/// How packets follow each other on a video connection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Framing {
    /// `PATH`: each with its length in front.
    Lengths,
    /// `SERVER_PATH`: the same, each inside a WebSocket message.
    WebSocket,
}

/// Passes on what the friend's application sends on a WebSocket, and says on the
/// same one when the friend falls behind.
pub(crate) async fn pass_back<R, W>(mut from: R, to: W, mut behind: mpsc::Receiver<u32>)
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let to = tokio::sync::Mutex::new(to);
    let packets = async {
        while let Some(packet) = Framing::WebSocket.read(&mut from).await {
            to.lock().await.write_all(&packet.bytes).await.ok()?;
        }
        None::<()>
    };
    let reports = async {
        while let Some(kbit) = behind.recv().await {
            to.lock().await.write_all(&behind_frame(kbit)).await.ok()?;
        }
        std::future::pending::<Option<()>>().await
    };
    tokio::select! {
        _ = packets => {},
        _ = reports => {},
    }
    let _ = to.lock().await.shutdown().await;
}

impl Framing {
    /// How an application's request for a video connection starts.
    pub(crate) fn request(self) -> String {
        match self {
            Self::Lengths => format!("POST {PATH} "),
            Self::WebSocket => format!("GET {SERVER_PATH} "),
        }
    }

    /// The next packet, or none when the connection ended or is not a video one.
    async fn read(self, from: &mut (impl AsyncRead + Unpin)) -> Option<Packet> {
        if self == Self::Lengths {
            let size = from.read_u16().await.ok()? as usize;
            if size == 0 || size > MAX_PACKET {
                return None;
            }
            let mut packet = vec![0; size];
            from.read_exact(&mut packet).await.ok()?;
            return Some(Packet::new(&packet));
        }
        // RFC 6455, 5.2. The frame goes on exactly as it came.
        let mut bytes = vec![0; 2];
        from.read_exact(&mut bytes).await.ok()?;
        let (whole_binary, masked) = (bytes[0] == 0x82, bytes[1] & 0x80 != 0);
        let mut size = usize::from(bytes[1] & 0x7f);
        if size > 125 {
            bytes.resize(if size == 126 { 4 } else { 10 }, 0);
            from.read_exact(&mut bytes[2..]).await.ok()?;
            size = bytes[2..].iter().fold(0usize, |size, byte| size << 8 | usize::from(*byte));
        }
        if size > MAX_PACKET + 2 {
            return None;
        }
        let payload = bytes.len() + if masked { 4 } else { 0 };
        let header = bytes.len();
        bytes.resize(payload + size, 0);
        from.read_exact(&mut bytes[header..]).await.ok()?;
        let mut start: Vec<u8> = bytes[payload..].iter().take(2 + 12).copied().collect();
        if masked {
            start.iter_mut().zip(bytes[header..payload].iter().cycle()).for_each(|(byte, mask)| *byte ^= mask);
        }
        let picture = start.get(2..).filter(|_| whole_binary).and_then(picture);
        Some(Packet { bytes, picture, came: Instant::now() })
    }
}

/// Packets on their way out. When the connection cannot keep up, whole pictures
/// are left out, the oldest first: half a picture is as good as none.
///
/// The largest one waiting is spared. It is the one all the others build on, a
/// key frame, and without it the other end would only ask for the next one,
/// which would not get through either.
///
/// A viewer sees that something is missing and asks for it again, and the video
/// server sends it again, up to three times. There was no room for it once, so
/// what is left out stays out.
#[derive(Default)]
struct Waiting {
    packets: Mutex<VecDeque<Packet>>,
    left_out: Mutex<LeftOut>,
    more: Notify,
    ended: AtomicBool,
}

/// The times of the last pictures left out. One sent again comes as another
/// stream (RFC 4588) with new numbers, but with the time it had.
#[derive(Default)]
struct LeftOut {
    all: HashSet<[u8; 4]>,
    order: VecDeque<[u8; 4]>,
}

impl LeftOut {
    fn add(&mut self, pictures: HashSet<Picture>) {
        for time in pictures.into_iter().map(time) {
            if self.all.insert(time) {
                self.order.push_back(time);
            }
        }
        while self.order.len() > REMEMBERED {
            self.order.pop_front().map(|oldest| self.all.remove(&oldest));
        }
    }
    fn has(&self, picture: Option<Picture>) -> bool {
        picture.is_some_and(|picture| self.all.contains(&time(picture)))
    }
}

fn time(picture: Picture) -> [u8; 4] {
    picture[..4].try_into().unwrap()
}

impl Waiting {
    fn put(&self, packet: Packet) {
        let mut packets = self.packets.lock().unwrap();
        if self.left_out.lock().unwrap().has(packet.picture) {
            return;
        }
        if packets.len() >= MAX_WAITING {
            self.left_out.lock().unwrap().add(leave_out(&mut packets, None, MAY_WAIT));
        }
        if packets.len() < MAX_WAITING {
            packets.push_back(packet);
        }
        drop(packets);
        self.more.notify_one();
    }

    /// Nothing more comes. Pictures are of no use then, a goodbye is.
    fn end(&self) {
        self.packets.lock().unwrap().retain(|packet| packet.picture.is_none());
        self.ended.store(true, Ordering::Release);
        self.more.notify_one();
    }

    /// The next packet to send, none after the end. `sending` is the picture the last one was from,
    /// and `may_wait` the bytes this connection sends in the longest wait.
    async fn next(&self, sending: Option<Picture>, may_wait: usize) -> Option<Packet> {
        loop {
            {
                let mut packets = self.packets.lock().unwrap();
                // Looked at once per picture, so a begun one is always finished.
                if packets.front().is_some_and(|packet| packet.picture != sending) {
                    self.left_out.lock().unwrap().add(leave_out(&mut packets, sending, may_wait));
                }
                let packet = packets.pop_front();
                if packet.is_some() || self.ended.load(Ordering::Acquire) {
                    return packet;
                }
            }
            self.more.notified().await;
        }
    }
}

fn leave_out(packets: &mut VecDeque<Packet>, sending: Option<Picture>, may_wait: usize) -> HashSet<Picture> {
    if packets.iter().map(|packet| packet.bytes.len()).sum::<usize>() <= may_wait {
        return HashSet::new();
    }
    // The pictures waiting, in order, with their sizes.
    let mut pictures: Vec<(Picture, usize)> = Vec::new();
    for packet in packets.iter() {
        let Some(this) = packet.picture.filter(|this| Some(*this) != sending) else { continue };
        match pictures.iter_mut().rev().find(|(other, _)| *other == this) {
            Some((_, size)) => *size += packet.bytes.len(),
            None => pictures.push((this, packet.bytes.len())),
        }
    }
    let mut from = 0;
    while let Some((at, largest)) =
        pictures[from..].iter().map(|(_, size)| *size).enumerate().max_by_key(|(_, size)| *size)
    {
        let all: usize = pictures[from..].iter().map(|(_, size)| size).sum();
        if all - largest <= may_wait {
            break;
        }
        from += at.max(1);
    }
    let left_out: HashSet<Picture> = pictures[..from].iter().map(|(this, _)| *this).collect();
    packets.retain(|packet| packet.picture.is_none_or(|this| !left_out.contains(&this)));
    left_out
}

/// While pictures are sent, QUIC takes little more than it can send at once.
/// Otherwise it would accept megabytes, and nothing here could be thrown away.
/// The second part says whether whoever shares hears about it when they wait.
pub(crate) struct ShortBacklog(Connection, Arc<AtomicBool>);

impl ShortBacklog {
    pub(crate) fn new(connection: Connection) -> Self {
        Self::hearing(connection, Arc::default())
    }
    /// For pictures whose sender hears about it when they wait.
    pub(crate) fn told(connection: Connection) -> Self {
        Self::hearing(connection, Arc::new(true.into()))
    }
    fn hearing(connection: Connection, heard: Arc<AtomicBool>) -> Self {
        Self(connection, heard)
    }
    /// Returns how many bytes the connection sends in the longest wait.
    fn adjust(&self) -> usize {
        let paths = self.0.paths();
        let Some(path) = paths.iter().find(|path| path.is_selected()).map(|path| path.stats()) else {
            return MAY_WAIT;
        };
        self.0.set_send_window(path.cwnd + (path.cwnd / 4).max(3_000));
        let longest = if self.1.load(Ordering::Relaxed) { LONGEST_WAIT_TOLD } else { LONGEST_WAIT };
        let round_trips = longest.as_secs_f64() / path.rtt.as_secs_f64().max(0.001);
        ((path.cwnd as f64 * round_trips) as usize).max(MAY_WAIT)
    }
}

impl Drop for ShortBacklog {
    fn drop(&mut self) {
        // Another call on this connection sets it again with its next packet.
        self.0.set_send_window(crate::host::SEND_WINDOW);
    }
}

/// Sees when more pictures come than the way to the friend takes, before any
/// have to be left out.
#[derive(Default)]
struct Behind {
    since: Option<Instant>,
    bytes: usize,
    told: Option<(Instant, Duration)>,
}

impl Behind {
    /// A packet of `bytes` went out after it `waited`. Returns the thousand bits
    /// per second which get through, when whoever shares should send less.
    fn sent(&mut self, now: Instant, waited: Duration, bytes: usize) -> Option<u32> {
        if waited < LATE {
            *self = Self::default();
            return None;
        }
        let since = *self.since.get_or_insert(now);
        self.bytes += bytes;
        let period = now.saturating_duration_since(since);
        if period < STANDING {
            return None;
        }
        let shorter = match self.told {
            Some((at, _)) if now.saturating_duration_since(at) < TELL_AGAIN => return None,
            Some((_, before)) => waited < before,
            None => false,
        };
        let kbit = (self.bytes as f64 * 8.0 / 1000.0 / period.as_secs_f64()) as u32;
        *self = Self { since: Some(now), bytes: 0, told: Some((now, waited)) };
        (!shorter).then_some(kbit)
    }
}

/// `relay_protocol::VIEWER_BEHIND_PING` as a friend's application would send it.
/// The mask of zeros leaves the text as it is.
pub(crate) fn behind_frame(kbit: u32) -> Vec<u8> {
    let text = format!("relay-behind {kbit}");
    [&[0x89, 0x80 | text.len() as u8, 0, 0, 0, 0], text.as_bytes()].concat()
}

/// Sends packets until there are no more, or the connection ends.
async fn send_waiting<W: AsyncWrite + Unpin>(
    waiting: &Waiting,
    writer: &mut W,
    write_deadline: Duration,
    backlog: Option<&ShortBacklog>,
    tell: Option<&mpsc::Sender<u32>>,
) -> Option<()> {
    let (mut sending, mut may_wait) = (None, MAY_WAIT);
    let mut behind = Behind::default();
    while let Some(packet) = waiting.next(sending, may_wait).await {
        sending = packet.picture;
        may_wait = backlog.map_or(usize::MAX, ShortBacklog::adjust);
        timeout(write_deadline, writer.write_all(&packet.bytes)).await.ok()?.ok()?;
        let (Some(tell), Some(_)) = (tell, packet.picture) else { continue };
        let now = Instant::now();
        if let Some(kbit) = behind.sent(now, now.saturating_duration_since(packet.came), packet.bytes.len()) {
            let _ = tell.try_send(kbit);
        }
    }
    Some(())
}

/// Passes packets on from a video connection on this computer to the other
/// one. Ends when either connection ends or sends something else. `tell` hears
/// what gets through while pictures wait.
pub(crate) async fn pass_on<R, W>(
    mut from: R,
    to: &mut W,
    framing: Framing,
    backlog: ShortBacklog,
    tell: Option<&mpsc::Sender<u32>>,
)
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let waiting = Waiting::default();
    let read = async {
        while let Some(packet) = framing.read(&mut from).await {
            waiting.put(packet);
        }
        waiting.end();
        std::future::pending::<()>().await
    };
    tokio::select! {
        _ = read => {},
        _ = send_waiting(&waiting, to, WRITE_DEADLINE, Some(&backlog), tell) => {},
    }
}

fn reply(status: StatusCode, text: String) -> Response<Body> {
    let mut result = Response::new(
        Full::new(Bytes::from(text))
            .map_err(|never| match never {})
            .boxed(),
    );
    *result.status_mut() = status;
    result
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    result
}

pub async fn handle(
    mut request: Request<Incoming>,
    port: u16,
    slots: Arc<Semaphore>,
    connection: Connection,
    server: crate::host::TellServer,
) -> Response<Body> {
    if port == 0
        || request.uri().query().is_some()
        || request.headers().contains_key("origin")
        || request.headers().contains_key("sec-fetch-site")
        || request.uri().authority().is_some()
        || request.uri().scheme().is_some()
    {
        return reply(StatusCode::FORBIDDEN, "Video is not available".into());
    }
    if request.method() == hyper::Method::GET {
        return reply(
            StatusCode::OK,
            format!("{{\"version\":1,\"media_udp_port\":{port}}}"),
        );
    }
    if request.method() != hyper::Method::POST
        || !crate::policy::is_upgrade(request.headers())
        || request
            .headers()
            .get("upgrade")
            .and_then(|v| v.to_str().ok())
            != Some("relay-media-v1")
        || request
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            != Some("0")
        || request.headers().contains_key("transfer-encoding")
    {
        return reply(StatusCode::BAD_REQUEST, "Invalid video connection".into());
    }
    let Ok(permit) = slots.try_acquire_owned() else {
        return reply(
            StatusCode::TOO_MANY_REQUESTS,
            "Video connection limit reached".into(),
        );
    };
    let Ok(socket) = UdpSocket::bind("127.0.0.1:0").await else {
        return reply(StatusCode::SERVICE_UNAVAILABLE, "Video is not ready".into());
    };
    if socket
        .connect((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .is_err()
    {
        return reply(StatusCode::SERVICE_UNAVAILABLE, "Video is not ready".into());
    }
    // A key frame comes at once, and Windows by default holds only 64 KB of it.
    let _ = socket2::SockRef::from(&socket).set_recv_buffer_size(1024 * 1024);
    let upgraded = hyper::upgrade::on(&mut request);
    let socket = Arc::new(socket);
    tokio::spawn(async move {
        let _permit = permit;
        let Ok(Ok(stream)) = timeout(Duration::from_secs(5), upgraded).await else {
            return;
        };
        let (reader, writer) = tokio::io::split(TokioIo::new(stream));
        let heard = Arc::<AtomicBool>::default();
        let backlog = ShortBacklog::hearing(connection, heard.clone());
        let (tell, mut behind) = mpsc::channel(1);
        let reports = async {
            while let Some(kbit) = behind.recv().await {
                heard.store(server.behind(kbit).await, Ordering::Relaxed);
            }
        };
        tokio::select! {
            _ = pump(reader, writer, socket, IDLE, WRITE_DEADLINE, Some(backlog), Some(&tell)) => {},
            _ = reports => {},
        }
    });
    let mut result = reply(StatusCode::SWITCHING_PROTOCOLS, String::new());
    result
        .headers_mut()
        .insert("connection", "upgrade".parse().unwrap());
    result
        .headers_mut()
        .insert("upgrade", "relay-media-v1".parse().unwrap());
    result
}

async fn pump<R, W>(
    mut reader: R,
    mut writer: W,
    socket: Arc<UdpSocket>,
    idle: Duration,
    write_deadline: Duration,
    backlog: Option<ShortBacklog>,
    tell: Option<&mpsc::Sender<u32>>,
) where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let socket_out = socket.clone();
    let outgoing = async move {
        let mut packet = [0; MAX_PACKET];
        loop {
            let size = timeout(idle, reader.read_u16()).await.ok()?.ok()? as usize;
            if size == 0 || size > MAX_PACKET {
                return None::<()>;
            }
            timeout(idle, reader.read_exact(&mut packet[..size]))
                .await
                .ok()?
                .ok()?;
            // An error here is about an earlier packet, sent while the media
            // server was away, and this one was not sent: send it once more.
            if socket_out.send(&packet[..size]).await.is_err() {
                let _ = socket_out.send(&packet[..size]).await;
            }
        }
    };
    let waiting = Waiting::default();
    let incoming_read = async {
        let mut packet = [0; MAX_PACKET + 1];
        loop {
            let Ok(size) = timeout(idle, socket.recv(&mut packet)).await.ok()? else {
                crate::after_udp_error().await;
                continue;
            };
            if size == 0 {
                return None::<()>;
            }
            if size > MAX_PACKET {
                continue;
            }
            waiting.put(Packet::new(&packet[..size]));
        }
    };
    let incoming_write = send_waiting(&waiting, &mut writer, write_deadline, backlog.as_ref(), tell);
    tokio::select! {
        _ = outgoing => {},
        _ = incoming_read => {},
        _ = incoming_write => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_media_server_restart_does_not_end_the_tunnel() {
        let sfu = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = sfu.local_addr().unwrap();
        let tunnel_udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        tunnel_udp.connect(address).await.unwrap();
        let (mut peer, server) = tokio::io::duplex(4096);
        let (server_read, server_write) = tokio::io::split(server);
        let handle = tokio::spawn(pump(
            server_read,
            server_write,
            Arc::new(tunnel_udp),
            Duration::from_secs(5),
            Duration::from_secs(2),
            None,
            None,
        ));
        // Nobody listens: the system answers each packet with an error.
        drop(sfu);
        for _ in 0..3 {
            peer.write_u16(4).await.unwrap();
            peer.write_all(b"lost").await.unwrap();
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        assert!(!handle.is_finished());
        let sfu = UdpSocket::bind(address).await.unwrap();
        peer.write_u16(4).await.unwrap();
        peer.write_all(b"back").await.unwrap();
        let mut packet = [0; 16];
        let (size, from) = timeout(Duration::from_secs(2), sfu.recv_from(&mut packet))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&packet[..size], b"back");
        sfu.send_to(b"hello", from).await.unwrap();
        let size = timeout(Duration::from_secs(2), peer.read_u16())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(size, 5);
        handle.abort();
    }

    #[tokio::test]
    async fn slow_writer_drops_excess_datagrams_without_closing_tunnel() {
        let sfu = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let tunnel_udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let sfu_addr = sfu.local_addr().unwrap();
        let tunnel_addr = tunnel_udp.local_addr().unwrap();
        tunnel_udp.connect(sfu_addr).await.unwrap();

        // Tiny duplex buffer forces backpressure on `incoming_write`.
        let (mut peer, server) = tokio::io::duplex(64);
        let (server_read, server_write) = tokio::io::split(server);
        let handle = tokio::spawn(pump(
            server_read,
            server_write,
            Arc::new(tunnel_udp),
            Duration::from_secs(5),
            Duration::from_secs(2),
            None,
            None,
        ));

        // Burst far more than the pipe holds while peer is stalled for 450 ms
        // (longer than the old 300 ms fatal write timeout).
        let burst = vec![0xABu8; 400];
        for _ in 0..320 {
            sfu.send_to(&burst, tunnel_addr).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(450)).await;
        assert!(!handle.is_finished(), "tunnel must survive momentary congestion");

        // Drain queued frames, then send a fresh marker packet after recovery.
        let marker = b"post-congestion-ok";
        let drain_and_verify = async {
            let mut buf = [0u8; MAX_PACKET];
            // Read until we have drained the queued burst, sending marker once reader is active.
            let mut sent_marker = false;
            let mut frames_read = 0usize;
            loop {
                let len = peer.read_u16().await.unwrap() as usize;
                peer.read_exact(&mut buf[..len]).await.unwrap();
                frames_read += 1;
                if &buf[..len] == marker {
                    return frames_read;
                }
                if !sent_marker && frames_read >= 8 {
                    sfu.send_to(marker, tunnel_addr).await.unwrap();
                    sent_marker = true;
                }
            }
        };
        let seen = timeout(Duration::from_secs(3), drain_and_verify)
            .await
            .expect("marker packet should arrive with intact framing");
        assert!(seen >= 9);
        handle.abort();
    }

    /// One picture's packets, `at` being its time.
    fn packets(at: u32, count: usize) -> impl Iterator<Item = Packet> {
        (0..count).map(move |_| {
            let mut packet = vec![0u8; 1000];
            (packet[0], packet[1]) = (0x80, 96);
            packet[4..8].copy_from_slice(&at.to_be_bytes());
            Packet::new(&packet)
        })
    }
    /// The times of the pictures left, with the packets of each.
    async fn left(waiting: &Waiting, may_wait: usize) -> Vec<(u32, usize)> {
        let (mut sending, mut left) = (None, Vec::<(u32, usize)>::new());
        while let Ok(Some(packet)) = timeout(Duration::from_millis(20), waiting.next(sending, may_wait)).await {
            sending = packet.picture;
            let Some(id) = sending else { continue };
            let at = u32::from_be_bytes(id[..4].try_into().unwrap());
            match left.last_mut() {
                Some((last, count)) if *last == at => *count += 1,
                _ => left.push((at, 1)),
            }
        }
        left
    }

    #[tokio::test]
    async fn too_much_waiting_leaves_out_whole_old_pictures() {
        let waiting = Waiting::default();
        (1..=10).flat_map(|at| packets(at, 10)).for_each(|packet| waiting.put(packet));
        assert_eq!(left(&waiting, 20_000).await, [(10, 10)]);
        // What fits is all sent.
        (11..=13).flat_map(|at| packets(at, 5)).for_each(|packet| waiting.put(packet));
        assert_eq!(left(&waiting, 20_000).await, [(11, 5), (12, 5), (13, 5)]);
    }

    /// Measured when a friend joined over a slow relay: a key frame of 95 kB was
    /// left out, asked for again and sent three times, for ten seconds.
    #[tokio::test]
    async fn a_picture_left_out_does_not_come_back_when_it_is_asked_for() {
        let waiting = Waiting::default();
        (1..=10).flat_map(|at| packets(at, 10)).for_each(|packet| waiting.put(packet));
        assert_eq!(left(&waiting, 20_000).await, [(10, 10)]);
        // The same packets on the stream for repeats.
        for _ in 0..3 {
            for mut packet in (1..=10).flat_map(|at| packets(at, 10)) {
                packet.picture.as_mut().unwrap()[7] = 1;
                waiting.put(packet);
            }
        }
        packets(11, 1).for_each(|packet| waiting.put(packet));
        // The tenth was not left out, so it is not ours to judge.
        assert_eq!(left(&waiting, 200_000).await, [(10, 30), (11, 1)]);
    }

    #[tokio::test]
    async fn only_so_many_pictures_left_out_are_remembered() {
        let mut left_out = LeftOut::default();
        for at in 0..REMEMBERED as u32 + 10 {
            left_out.add([packets(at, 1).next().unwrap().picture.unwrap()].into());
        }
        assert_eq!((left_out.all.len(), left_out.order.len()), (REMEMBERED, REMEMBERED));
        assert!(!left_out.has(packets(0, 1).next().unwrap().picture));
        assert!(left_out.has(packets(REMEMBERED as u32, 1).next().unwrap().picture));
    }

    #[tokio::test]
    async fn a_key_frame_is_kept_whole_with_the_pictures_after_it() {
        let waiting = Waiting::default();
        (1..=5).flat_map(|at| packets(at, 5)).for_each(|packet| waiting.put(packet));
        packets(6, 200).for_each(|packet| waiting.put(packet));
        (7..=10).flat_map(|at| packets(at, 2)).for_each(|packet| waiting.put(packet));
        assert_eq!(left(&waiting, 20_000).await, [(6, 200), (7, 2), (8, 2), (9, 2), (10, 2)]);
    }

    #[tokio::test]
    async fn a_begun_picture_is_finished_and_what_keeps_the_call_alive_is_sent() {
        let waiting = Waiting::default();
        packets(1, 30).for_each(|packet| waiting.put(packet));
        let first = waiting.next(None, usize::MAX).await.unwrap();
        waiting.put(Packet::new(b"\0\x01 a connectivity check"));
        (2..=9).flat_map(|at| packets(at, 10)).for_each(|packet| waiting.put(packet));
        let (mut sending, mut begun, mut other) = (first.picture, 1, 0);
        while let Ok(Some(packet)) = timeout(Duration::from_millis(20), waiting.next(sending, 20_000)).await {
            begun += usize::from(packet.picture == first.picture);
            other += usize::from(packet.picture.is_none());
            sending = packet.picture;
        }
        assert_eq!((begun, other), (30, 1));
    }

    #[tokio::test]
    async fn the_number_waiting_is_bounded() {
        let waiting = Waiting::default();
        for at in 0..3 * MAX_WAITING as u32 {
            packets(at, 1).for_each(|packet| waiting.put(packet));
            waiting.put(Packet::new(b"flood"));
            assert!(waiting.packets.lock().unwrap().len() <= MAX_WAITING);
        }
    }

    #[tokio::test]
    async fn websocket_packets_go_on_as_they_came_and_show_their_picture() {
        use tokio_tungstenite::tungstenite::{
            protocol::{Role, WebSocketConfig},
            Message, WebSocket,
        };
        let video = packets(7, 1).next().unwrap();
        // The application masks what it sends, the server does not.
        for role in [Role::Client, Role::Server] {
            let written = std::io::Cursor::new(Vec::new());
            let mut socket = WebSocket::from_raw_socket(written, role, Some(WebSocketConfig::default()));
            let small = Packet::new(b"\0\x01 a check");
            for message in [
                Message::Binary(video.bytes.clone().into()),
                Message::Binary(small.bytes.clone().into()),
                Message::Ping(vec![1, 2].into()),
                Message::Close(None),
            ] {
                socket.send(message).unwrap();
            }
            let written = std::mem::take(socket.get_mut().get_mut());
            let (mut from, mut read) = (written.as_slice(), Vec::new());
            let mut pictures = Vec::new();
            while let Some(packet) = Framing::WebSocket.read(&mut from).await {
                read.extend(packet.bytes);
                pictures.push(packet.picture);
            }
            assert_eq!(read, written);
            assert_eq!(pictures, [video.picture, None, None, None]);
        }
        // Far too large for a packet: not a video connection.
        let mut large = &[0x82u8, 127, 0, 0, 0, 0, 1, 0, 0, 0][..];
        assert!(Framing::WebSocket.read(&mut large).await.is_none());
    }

    #[tokio::test]
    async fn a_goodbye_is_sent_after_the_end_but_old_pictures_are_not() {
        let waiting = Waiting::default();
        packets(1, 3).for_each(|packet| waiting.put(packet));
        waiting.put(Packet::new(b"goodbye"));
        waiting.end();
        assert_eq!(waiting.next(None, usize::MAX).await.unwrap().bytes, b"\0\x07goodbye");
        assert!(waiting.next(None, usize::MAX).await.is_none());
    }
}
