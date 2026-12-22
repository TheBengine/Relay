//! One admitted QUIC stream carries one bounded WebRTC UDP allocation.
//! The destination is the host's configured SFU port, never a peer-supplied address.
use crate::host::Body;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{body::Incoming, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use iroh::endpoint::Connection;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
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
/// Pictures older than this are of no use to a call. Shorter would never let a
/// whole key frame through on a slow connection.
const TOO_OLD: Duration = Duration::from_millis(700);
/// What is kept when the rest is thrown away, so the picture goes on from now.
const STILL_FRESH: Duration = Duration::from_millis(100);
/// Packets waiting at most, whatever their age.
const MAX_WAITING: usize = 1024;

/// Packets on their way out. When the connection cannot keep up, the backlog is
/// thrown away in one piece: what follows is whole again, and nobody watches
/// pictures from seconds ago.
#[derive(Default)]
struct Waiting {
    packets: Mutex<VecDeque<(Instant, Vec<u8>)>>,
    more: Notify,
}

impl Waiting {
    fn put(&self, packet: Vec<u8>) {
        let now = Instant::now();
        let mut packets = self.packets.lock().unwrap();
        if packets.len() >= MAX_WAITING {
            Self::forget_old(&mut packets, now);
            packets.truncate(MAX_WAITING - 1);
        }
        packets.push_back((now, packet));
        drop(packets);
        self.more.notify_one();
    }

    async fn next(&self) -> Vec<u8> {
        loop {
            {
                let now = Instant::now();
                let mut packets = self.packets.lock().unwrap();
                if packets.front().is_some_and(|(since, _)| now.duration_since(*since) > TOO_OLD) {
                    Self::forget_old(&mut packets, now);
                }
                if let Some((_, packet)) = packets.pop_front() {
                    return packet;
                }
            }
            self.more.notified().await;
        }
    }

    fn forget_old(packets: &mut VecDeque<(Instant, Vec<u8>)>, now: Instant) {
        packets.retain(|(since, _)| now.duration_since(*since) <= STILL_FRESH);
    }
}

/// While pictures are sent, QUIC takes little more than it can send at once.
/// Otherwise it would accept megabytes, and nothing here could be thrown away.
pub(crate) struct ShortBacklog(Connection);

impl ShortBacklog {
    pub(crate) fn new(connection: Connection) -> Self {
        Self(connection)
    }
    fn adjust(&self) {
        let paths = self.0.paths();
        let window = paths.iter().find(|path| path.is_selected()).map(|path| path.stats().cwnd);
        if let Some(window) = window {
            self.0.set_send_window(window + (window / 4).max(3_000));
        }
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
    loop {
        let packet = waiting.next().await;
        if let Some(backlog) = backlog {
            backlog.adjust();
        }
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

    #[tokio::test]
    async fn a_backlog_is_thrown_away_and_the_newest_packets_are_kept() {
        let waiting = Waiting::default();
        waiting.put(b"old".to_vec());
        waiting.put(b"old too".to_vec());
        tokio::time::sleep(TOO_OLD + Duration::from_millis(50)).await;
        waiting.put(b"new".to_vec());
        waiting.put(b"newer".to_vec());
        assert_eq!(waiting.next().await, b"new");
        assert_eq!(waiting.next().await, b"newer");
        assert!(timeout(Duration::from_millis(20), waiting.next()).await.is_err());
    }

    #[tokio::test]
    async fn a_short_wait_loses_nothing_and_the_number_waiting_is_bounded() {
        let waiting = Waiting::default();
        for n in 0..MAX_WAITING as u32 {
            waiting.put(n.to_be_bytes().to_vec());
        }
        tokio::time::sleep(STILL_FRESH + Duration::from_millis(50)).await;
        assert_eq!(waiting.next().await, 0u32.to_be_bytes());
        for _ in 0..3 * MAX_WAITING {
            waiting.put(b"flood".to_vec());
        }
        assert!(waiting.packets.lock().unwrap().len() <= MAX_WAITING);
    }
}
