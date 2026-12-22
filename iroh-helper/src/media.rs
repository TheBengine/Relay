//! One admitted QUIC stream carries one bounded WebRTC UDP allocation.
//! The destination is the host's configured SFU port, never a peer-supplied address.
use crate::host::Body;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{body::Incoming, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::UdpSocket,
    sync::{mpsc, Semaphore},
    time::timeout,
};

pub const PATH: &str = "/_relay/media";
const MAX_PACKET: usize = 1600;
const IDLE: Duration = Duration::from_secs(90);
const WRITE_DEADLINE: Duration = Duration::from_secs(15);
const INCOMING_QUEUE: usize = 256;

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
        pump(reader, writer, socket, IDLE, WRITE_DEADLINE).await;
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
    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(INCOMING_QUEUE);
    let incoming_read = async move {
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
            // Drop excess RTP datagrams at the UDP boundary when the QUIC
            // link is momentarily congested, instead of tearing down the
            // entire media tunnel or corrupting stream framing.
            let _ = tx.try_send(packet[..size].to_vec());
        }
    };
    let incoming_write = async move {
        while let Some(frame) = rx.recv().await {
            timeout(write_deadline, async {
                writer.write_u16(frame.len() as u16).await?;
                writer.write_all(&frame).await
            })
            .await
            .ok()?
            .ok()?;
        }
        None::<()>
    };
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
        ));

        // Burst more packets than INCOMING_QUEUE while peer is stalled for 450 ms
        // (longer than the old 300 ms fatal write timeout).
        let burst = vec![0xABu8; 400];
        for _ in 0..(INCOMING_QUEUE + 64) {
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
}
