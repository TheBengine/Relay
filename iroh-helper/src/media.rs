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
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::UdpSocket,
    sync::{Notify, Semaphore},
    time::timeout,
};

pub const PATH: &str = "/_relay/media";
const MAX_PACKET: usize = 1600;
const IDLE: Duration = Duration::from_secs(90);
const WRITE_DEADLINE: Duration = Duration::from_secs(15);
/// Pictures which wait for longer than this are thrown away.
const LONGEST_WAIT: Duration = Duration::from_millis(700);
/// This much may always wait, however slow the connection seems.
const MAY_WAIT: usize = 16 * 1024;
/// Packets waiting at most, whatever their size.
const MAX_WAITING: usize = 2048;

/// The picture a packet is a part of: stream and timestamp from its RTP header,
/// which is not encrypted. Other packets keep the call alive and have none.
fn picture(packet: &[u8]) -> Option<[u8; 8]> {
    let rtp = packet.len() >= 12 && packet[0] >> 6 == 2 && !(64..96).contains(&(packet[1] & 0x7f));
    rtp.then(|| packet[4..12].try_into().unwrap())
}

/// Packets on their way out. When the connection cannot keep up, whole pictures
/// are left out, the oldest first: half a picture is as good as none.
///
/// The largest one waiting is spared. It is the one all the others build on, a
/// key frame, and without it the other end would only ask for the next one,
/// which would not get through either.
#[derive(Default)]
struct Waiting {
    packets: Mutex<VecDeque<Vec<u8>>>,
    more: Notify,
}

impl Waiting {
    fn put(&self, packet: Vec<u8>) {
        let mut packets = self.packets.lock().unwrap();
        if packets.len() >= MAX_WAITING {
            leave_out(&mut packets, None, MAY_WAIT);
        }
        if packets.len() < MAX_WAITING {
            packets.push_back(packet);
        }
        drop(packets);
        self.more.notify_one();
    }

    /// The next packet to send. `sending` is the picture the last one was from,
    /// and `may_wait` the bytes this connection sends in `LONGEST_WAIT`.
    async fn next(&self, sending: Option<[u8; 8]>, may_wait: usize) -> Vec<u8> {
        loop {
            {
                let mut packets = self.packets.lock().unwrap();
                // Looked at once per picture, so a begun one is always finished.
                if packets.front().is_some_and(|packet| picture(packet) != sending) {
                    leave_out(&mut packets, sending, may_wait);
                }
                if let Some(packet) = packets.pop_front() {
                    return packet;
                }
            }
            self.more.notified().await;
        }
    }
}

fn leave_out(packets: &mut VecDeque<Vec<u8>>, sending: Option<[u8; 8]>, may_wait: usize) {
    if packets.iter().map(Vec::len).sum::<usize>() <= may_wait {
        return;
    }
    // The pictures waiting, in order, with their sizes.
    let mut pictures: Vec<([u8; 8], usize)> = Vec::new();
    for packet in packets.iter() {
        let Some(this) = picture(packet).filter(|this| Some(*this) != sending) else { continue };
        match pictures.iter_mut().rev().find(|(other, _)| *other == this) {
            Some((_, size)) => *size += packet.len(),
            None => pictures.push((this, packet.len())),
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
    let left_out: HashSet<[u8; 8]> = pictures[..from].iter().map(|(this, _)| *this).collect();
    packets.retain(|packet| picture(packet).is_none_or(|this| !left_out.contains(&this)));
}

/// While pictures are sent, QUIC takes little more than it can send at once.
/// Otherwise it would accept megabytes, and nothing here could be thrown away.
pub(crate) struct ShortBacklog(Connection);

impl ShortBacklog {
    pub(crate) fn new(connection: Connection) -> Self {
        Self(connection)
    }
    /// Returns how many bytes the connection sends in `LONGEST_WAIT`.
    fn adjust(&self) -> usize {
        let paths = self.0.paths();
        let Some(path) = paths.iter().find(|path| path.is_selected()).map(|path| path.stats()) else {
            return MAY_WAIT;
        };
        self.0.set_send_window(path.cwnd + (path.cwnd / 4).max(3_000));
        let round_trips = LONGEST_WAIT.as_secs_f64() / path.rtt.as_secs_f64().max(0.001);
        ((path.cwnd as f64 * round_trips) as usize).max(MAY_WAIT)
    }
}

impl Drop for ShortBacklog {
    fn drop(&mut self) {
        // Another call on this connection sets it again with its next packet.
        self.0.set_send_window(crate::host::SEND_WINDOW);
    }
}

/// Sends packets, each with its length in front, until the connection ends.
async fn send_waiting<W: AsyncWrite + Unpin>(
    waiting: &Waiting,
    writer: &mut W,
    write_deadline: Duration,
    backlog: Option<&ShortBacklog>,
) -> Option<()> {
    let (mut sending, mut may_wait) = (None, MAY_WAIT);
    loop {
        let packet = waiting.next(sending, may_wait).await;
        sending = picture(&packet);
        may_wait = backlog.map_or(usize::MAX, ShortBacklog::adjust);
        timeout(write_deadline, async {
            writer.write_u16(packet.len() as u16).await?;
            writer.write_all(&packet).await
        })
        .await
        .ok()?
        .ok()?;
    }
}

/// The friend's pictures: from Relay's local video connection to the host.
/// Ends when that connection ends or sends something which is not a packet.
pub(crate) async fn send_from_app<R, W>(mut from: R, to: &mut W, backlog: ShortBacklog)
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let waiting = Waiting::default();
    let read = async {
        loop {
            let size = from.read_u16().await.ok()? as usize;
            if size == 0 || size > MAX_PACKET {
                return None::<()>;
            }
            let mut packet = vec![0; size];
            from.read_exact(&mut packet).await.ok()?;
            waiting.put(packet);
        }
    };
    tokio::select! {
        _ = read => {},
        _ = send_waiting(&waiting, to, WRITE_DEADLINE, Some(&backlog)) => {},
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
        let backlog = ShortBacklog::new(connection);
        pump(reader, writer, socket, IDLE, WRITE_DEADLINE, Some(backlog)).await;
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
            waiting.put(packet[..size].to_vec());
        }
    };
    let incoming_write = send_waiting(&waiting, &mut writer, write_deadline, backlog.as_ref());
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
    fn packets(at: u32, count: usize) -> impl Iterator<Item = Vec<u8>> {
        (0..count).map(move |_| {
            let mut packet = vec![0u8; 1000];
            (packet[0], packet[1]) = (0x80, 96);
            packet[4..8].copy_from_slice(&at.to_be_bytes());
            packet
        })
    }
    /// The times of the pictures left, with the packets of each.
    async fn left(waiting: &Waiting, may_wait: usize) -> Vec<(u32, usize)> {
        let (mut sending, mut left) = (None, Vec::<(u32, usize)>::new());
        while let Ok(packet) = timeout(Duration::from_millis(20), waiting.next(sending, may_wait)).await {
            sending = picture(&packet);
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
        (1..=3).flat_map(|at| packets(at, 5)).for_each(|packet| waiting.put(packet));
        assert_eq!(left(&waiting, 20_000).await, [(1, 5), (2, 5), (3, 5)]);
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
        let first = waiting.next(None, usize::MAX).await;
        waiting.put(b"\0\x01 a connectivity check".to_vec());
        (2..=9).flat_map(|at| packets(at, 10)).for_each(|packet| waiting.put(packet));
        let (mut sending, mut begun, mut other) = (picture(&first), 1, 0);
        while let Ok(packet) = timeout(Duration::from_millis(20), waiting.next(sending, 20_000)).await {
            begun += usize::from(picture(&packet) == picture(&first));
            other += usize::from(picture(&packet).is_none());
            sending = picture(&packet);
        }
        assert_eq!((begun, other), (30, 1));
    }

    #[tokio::test]
    async fn the_number_waiting_is_bounded() {
        let waiting = Waiting::default();
        for at in 0..3 * MAX_WAITING as u32 {
            packets(at, 1).for_each(|packet| waiting.put(packet));
            waiting.put(b"flood".to_vec());
            assert!(waiting.packets.lock().unwrap().len() <= MAX_WAITING);
        }
    }
}
