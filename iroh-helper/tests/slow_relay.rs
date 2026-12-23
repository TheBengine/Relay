//! A call through a relay which lets less through than the call wants to send,
//! as iroh's public relays do. They lose nothing: they read the connection more
//! slowly, so whatever is sent too much waits in a queue somewhere on the way.
mod common;

use common::*;
use futures_util::{
    stream::{SplitSink, SplitStream},
    SinkExt, StreamExt,
};
use relay_iroh::{
    client::{Client, RouteSpec},
    host::{HostConfig, HostService},
    token, Network,
};
use std::{
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio_tungstenite::{tungstenite::Message, WebSocketStream};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    time::{sleep, sleep_until, timeout},
};

/// Bytes on their way over a long line. What waits here is bounded like a
/// network's own buffer, so a relay that stops reading is still felt.
const ONE_WAY: Duration = Duration::from_millis(10);
const LINE_HOLDS: usize = 64 * 1024;

async fn one_way(mut from: tokio::net::tcp::OwnedReadHalf, mut to: tokio::net::tcp::OwnedWriteHalf) {
    let room = Arc::new(tokio::sync::Semaphore::new(LINE_HOLDS));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(tokio::time::Instant, Vec<u8>)>();
    let free = room.clone();
    tokio::spawn(async move {
        while let Some((due, bytes)) = rx.recv().await {
            sleep_until(due).await;
            if to.write_all(&bytes).await.is_err() {
                return;
            }
            free.add_permits(bytes.len());
        }
    });
    let mut buffer = vec![0u8; 16 * 1024];
    while let Ok(n @ 1..) = from.read(&mut buffer).await {
        room.acquire_many(n as u32).await.unwrap().forget();
        if tx.send((tokio::time::Instant::now() + ONE_WAY, buffer[..n].to_vec())).is_err() {
            return;
        }
    }
}

/// A relay behind a line of 10 ms each way. Returns the address both ends use.
async fn relay(bytes_per_second: u32) -> (iroh_relay::server::Server, iroh::RelayUrl) {
    use iroh_relay::server::{ClientRateLimit, RelayConfig, Server, ServerConfig};
    let mut relay = RelayConfig::new(([127, 0, 0, 1], 0));
    let mut limit = ClientRateLimit::new(NonZeroU32::new(bytes_per_second).unwrap());
    limit.max_burst_bytes = NonZeroU32::new(bytes_per_second / 2);
    relay.limits.client_rx = Some(limit);
    let mut config = ServerConfig::default();
    config.relay = Some(relay);
    let server = Server::spawn(config).await.unwrap();
    let real = server.http_addr().unwrap();
    let line = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", line.local_addr().unwrap()).parse().unwrap();
    tokio::spawn(async move {
        while let Ok((near, _)) = line.accept().await {
            let Ok(far) = TcpStream::connect(real).await else { continue };
            near.set_nodelay(true).unwrap();
            far.set_nodelay(true).unwrap();
            let ((a, b), (c, d)) = (near.into_split(), far.into_split());
            tokio::spawn(one_way(a, d));
            tokio::spawn(one_way(c, b));
        }
    });
    (server, url)
}

fn stamp(start: Instant, size: usize) -> Vec<u8> {
    let mut packet = vec![0u8; size];
    packet[..8].copy_from_slice(&(start.elapsed().as_micros() as u64).to_le_bytes());
    packet
}
/// The same as a part of picture number `at`, with an RTP header in front.
fn part(start: Instant, at: u32) -> Vec<u8> {
    let mut packet = vec![0u8; 12];
    (packet[0], packet[1]) = (0x80, 96);
    packet[4..8].copy_from_slice(&at.to_be_bytes());
    packet.extend(stamp(start, 1088));
    packet
}
fn age_ms(start: Instant, packet: &[u8]) -> f64 {
    let sent = u64::from_le_bytes(packet[..8].try_into().unwrap());
    (start.elapsed().as_micros() as u64 - sent) as f64 / 1000.0
}

#[derive(Default)]
struct Ages {
    sent: usize,
    /// Packets of the one large picture which arrived.
    key_frame: usize,
    ms: Vec<f64>,
}
impl Ages {
    fn at(&self, percent: usize) -> f64 {
        let mut all = self.ms.clone();
        all.sort_by(f64::total_cmp);
        all.get((all.len().max(1) - 1) * percent / 100).copied().unwrap_or(f64::INFINITY)
    }
    fn say(&self, what: &str) {
        println!(
            "{what:9} {:5} of {:5} arrived, delay median {:5.0} ms, 95 % {:5.0} ms, most {:5.0} ms",
            self.ms.len(), self.sent, self.at(50), self.at(95), self.at(100)
        );
    }
}

struct Measured {
    voice: Ages,
    video: Ages,
    requests: Ages,
    reports: Vec<u32>,
}

/// The number of the large picture.
const KEY_FRAME: u32 = 13;

#[derive(Clone, Copy, Debug)]
enum Sharing {
    Host,
    Friend,
}

/// The two ways an application reaches the video server.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// `/_relay/media`, straight from the host's helper.
    Helper,
    /// `/api/rtc/media`, a WebSocket of the community's server.
    Server,
}

/// Thousand bits per second which get through, as the host's helper reports it.
type Reports = Arc<Mutex<Vec<u32>>>;

/// A community whose server offers its own way to the video server.
async fn with_video(community: u16, sfu: u16, reports: Reports) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let reports = reports.clone();
            tokio::spawn(async move {
                let mut head = [0u8; 19];
                while socket.peek(&mut head).await.unwrap() < head.len() {
                    sleep(Duration::from_millis(1)).await;
                }
                if head == *b"POST /api/rtc/behin" {
                    // As relay-server answers when somebody shares.
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(socket.read_u8().await.unwrap());
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request.contains(&format!("x-relay-network-ingress: {INGRESS}\r\n")), "{request}");
                    assert!(request.contains("x-relay-network-peer: 100."), "{request}");
                    let (_, kbit) = request.lines().next().unwrap().split_once("?kbit=").unwrap();
                    reports.lock().unwrap().push(kbit.split(' ').next().unwrap().parse().unwrap());
                    let answer = b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n";
                    socket.write_all(answer).await.unwrap();
                    return;
                }
                if head != *b"GET /api/rtc/media " {
                    let mut plain = TcpStream::connect(("127.0.0.1", community)).await.unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut socket, &mut plain).await;
                    return;
                }
                // As relay-server does it: a packet with its length per message.
                let (mut to, mut from) = tokio_tungstenite::accept_async(socket).await.unwrap().split();
                let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
                udp.connect(("127.0.0.1", sfu)).await.unwrap();
                let mut packet = [0u8; 2048];
                loop {
                    tokio::select! {
                        Some(Ok(message)) = from.next() => {
                            if message.is_binary() {
                                udp.send(&message.into_data()[2..]).await.unwrap();
                            } else if let Message::Ping(text) = message {
                                let text = String::from_utf8(text.to_vec()).unwrap();
                                let kbit = text.strip_prefix("relay-behind ").unwrap();
                                reports.lock().unwrap().push(kbit.parse().unwrap());
                            }
                        }
                        Ok(n) = udp.recv(&mut packet) => {
                            if to.send(framed(&packet[..n]).into()).await.is_err() {
                                return;
                            }
                        }
                        else => return,
                    }
                }
            });
        }
    });
    port
}

fn framed(packet: &[u8]) -> Vec<u8> {
    [&(packet.len() as u16).to_be_bytes(), packet].concat()
}

/// The application's end of its video connection.
enum FromHost {
    Helper(tokio::net::tcp::OwnedReadHalf),
    Server(SplitStream<WebSocketStream<TcpStream>>),
}
enum ToHost {
    Helper(tokio::net::tcp::OwnedWriteHalf),
    Server(SplitSink<WebSocketStream<TcpStream>, Message>),
}
impl FromHost {
    async fn packet(&mut self) -> Vec<u8> {
        match self {
            Self::Helper(stream) => {
                let mut packet = vec![0; stream.read_u16().await.unwrap().into()];
                stream.read_exact(&mut packet).await.unwrap();
                packet
            }
            Self::Server(stream) => loop {
                // An older server also answers the helper's report.
                let message = stream.next().await.unwrap().unwrap();
                if message.is_binary() {
                    return message.into_data()[2..].to_vec();
                }
            },
        }
    }
}
impl ToHost {
    async fn packet(&mut self, packet: &[u8]) {
        match self {
            Self::Helper(stream) => stream.write_all(&framed(packet)).await.unwrap(),
            Self::Server(stream) => stream.send(framed(packet).into()).await.unwrap(),
        }
    }
}

/// One end talks and shares `video` bytes of picture per second, and the other
/// listens, over a relay which takes `limit` bytes per second from each.
/// The second second has a picture of at least `key_frame` packets.
async fn call(way: Way, who: Sharing, limit: u32, video: u32, key_frame: u32) -> Measured {
    measure(way, who, limit, video, key_frame, false).await
}

/// `follows`: whoever shares lowers the rate when the server says so.
async fn measure(way: Way, who: Sharing, limit: u32, video: u32, key_frame: u32, follows: bool) -> Measured {
    let reports = Reports::default();
    let (_relay, url) = relay(limit).await;
    let network = Network::OnlyRelay(url.clone());
    let community = community().await;
    let voice = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let sfu = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let token = token::new_token().unwrap();
    let host = HostService::start(HostConfig {
        secret_key: iroh::SecretKey::from_bytes(&token::random_bytes::<32>().unwrap()),
        token: token.clone(),
        peer_port: with_video(community.tcp, sfu.local_addr().unwrap().port(), reports.clone()).await,
        ingress_token: INGRESS.into(),
        udp_port: voice.local_addr().unwrap().port(),
        media_udp_port: sfu.local_addr().unwrap().port(),
        network: network.clone(),
    })
    .await
    .unwrap();
    assert!(host.wait_online(Duration::from_secs(10)).await);
    let client = Client::new(network).await.unwrap();
    let route = client
        .route(RouteSpec { id: host.endpoint_id(), relay: Some(url), token, direct: Vec::new() })
        .await
        .unwrap();
    assert_eq!(client.path(&host.endpoint_id()).await.kind, "relay");

    // The friend's app: one voice socket, one video tunnel.
    let app = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    app.connect(("127.0.0.1", route.voice_udp_port)).await.unwrap();
    let mut tunnel = TcpStream::connect(route.http).await.unwrap();
    let (mut from_host, mut to_host) = match way {
        Way::Helper => {
            tunnel.write_all(b"POST /_relay/media HTTP/1.1\r\nHost: relay\r\nConnection: upgrade\r\nUpgrade: relay-media-v1\r\nContent-Length: 0\r\n\r\n").await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(tunnel.read_u8().await.unwrap());
            }
            assert!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
            let (from, to) = tunnel.into_split();
            (FromHost::Helper(from), ToHost::Helper(to))
        }
        Way::Server => {
            let url = format!("ws://{}/api/rtc/media", route.http);
            let (socket, _) = tokio_tungstenite::client_async(url, tunnel).await.unwrap();
            let (to, from) = socket.split();
            (FromHost::Server(from), ToHost::Server(to))
        }
    };
    app.send(b"hello").await.unwrap();
    let mut buffer = [0u8; 2048];
    let (_, voice_peer) = timeout(Duration::from_secs(5), voice.recv_from(&mut buffer)).await.unwrap().unwrap();
    to_host.packet(b"hello").await;
    let (_, sfu_peer) = timeout(Duration::from_secs(5), sfu.recv_from(&mut buffer)).await.unwrap().unwrap();

    let app = Arc::new(app);

    let start = Instant::now();
    let end = start + Duration::from_secs(9);
    let heard: Arc<Mutex<Ages>> = Arc::default();
    let seen: Arc<Mutex<Ages>> = Arc::default();
    let listening = {
        let heard = heard.clone();
        let ear = match who {
            Sharing::Host => app.clone(),
            Sharing::Friend => voice.clone(),
        };
        tokio::spawn(async move {
            let mut packet = [0u8; 2048];
            while let Ok(n) = ear.recv(&mut packet).await {
                heard.lock().unwrap().ms.push(age_ms(start, &packet[..n]));
            }
        })
    };
    let watching = {
        let seen = seen.clone();
        let sfu = sfu.clone();
        tokio::spawn(async move {
            loop {
                let packet = match who {
                    Sharing::Host => from_host.packet().await,
                    Sharing::Friend => {
                        let mut packet = vec![0; 2048];
                        let n = sfu.recv(&mut packet).await.unwrap();
                        packet.truncate(n);
                        packet
                    }
                };
                let at = u32::from_be_bytes(packet[4..8].try_into().unwrap());
                let mut seen = seen.lock().unwrap();
                seen.ms.push(age_ms(start, &packet[12..]));
                seen.key_frame += usize::from(at == KEY_FRAME);
            }
        })
    };
    let talking = {
        let heard = heard.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(20));
            while Instant::now() < end {
                every.tick().await;
                let packet = stamp(start, 120);
                match who {
                    Sharing::Host => voice.send_to(&packet, voice_peer).await.unwrap(),
                    Sharing::Friend => app.send(&packet).await.unwrap(),
                };
                heard.lock().unwrap().sent += 1;
            }
        })
    };
    let sharing = {
        let (seen, reports) = (seen.clone(), reports.clone());
        tokio::spawn(async move {
            // A picture is a burst of packets, 12 times a second.
            let mut every = tokio::time::interval(Duration::from_millis(83));
            for at in 1.. {
                every.tick().await;
                if Instant::now() >= end {
                    break;
                }
                let told = reports.lock().unwrap().iter().min().map(|kbit| kbit * 125 * 3 / 4);
                let video = told.filter(|_| follows).map_or(video, |told| told.min(video));
                let small = (video / 12).div_ceil(1100);
                for n in 1..=if at == KEY_FRAME { small.max(key_frame) } else { small } {
                    let packet = part(start, at);
                    match who {
                        Sharing::Host => {
                            sfu.send_to(&packet, sfu_peer).await.unwrap();
                        }
                        Sharing::Friend => {
                            to_host.packet(&packet).await;
                        }
                    }
                    seen.lock().unwrap().sent += 1;
                    // A large picture comes quickly, but not all in one moment.
                    if n % 20 == 0 {
                        sleep(Duration::from_millis(2)).await;
                    }
                }
            }
            // The connection stays open until everything was counted.
            to_host
        })
    };
    let mut requests = Ages::default();
    while Instant::now() < end {
        let began = Instant::now();
        requests.sent += 1;
        let answer = timeout(Duration::from_secs(9), http(route.http, &get("/api/health", ""))).await;
        if answer.is_ok_and(|(status, _)| status.contains("200")) {
            requests.ms.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        sleep(Duration::from_millis(500)).await;
    }
    let (_, open) = tokio::join!(talking, sharing);
    sleep(Duration::from_millis(500)).await;
    listening.abort();
    watching.abort();
    drop(open);
    client.close().await;
    host.stop().await;
    let take = |ages: Arc<Mutex<Ages>>| std::mem::take(&mut *ages.lock().unwrap());
    let measured = Measured { voice: take(heard), video: take(seen), requests, reports: reports.lock().unwrap().clone() };
    println!("{way:?}, {who:?} shares, limit {} kbit/s, picture {} kbit/s", limit / 125, video / 125);
    measured.voice.say("voice");
    measured.video.say("picture");
    measured.requests.say("requests");
    println!("reports {:?}", measured.reports);
    measured
}

/// With a sender which only looks at loss, voice came 3 to 6 seconds late here
/// and half of it was thrown away. The limits are far from both that and what a
/// quiet computer measures (0.1 s, and 0.3 s for the slowest), because this runs
/// in real time next to other work. How short the queue stays exactly is tested
/// in calm.rs, without a clock.
fn assert_usable(measured: &Measured) {
    let Measured { voice, video, requests, .. } = measured;
    assert!(voice.ms.len() * 100 >= voice.sent * 98, "voice was lost");
    assert!(voice.at(50) < 500.0 && voice.at(95) < 1500.0, "voice comes late");
    // Not all of it fits, so some is left out. What comes is from now.
    assert!(video.ms.len() * 100 >= video.sent * 20, "hardly any picture");
    assert!(video.at(95) < 2500.0, "the picture is old");
    assert_eq!(requests.ms.len(), requests.sent, "a request failed");
    assert!(requests.at(50) < 1000.0, "requests take long");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_screen_stays_fresh_on_a_slow_relay() {
    assert_usable(&call(Way::Helper, Sharing::Host, 62_500, 125_000, 0).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friends_shared_screen_stays_fresh_on_a_slow_relay() {
    assert_usable(&call(Way::Helper, Sharing::Friend, 62_500, 125_000, 0).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_screen_through_the_server_stays_fresh_on_a_slow_relay() {
    assert_usable(&call(Way::Server, Sharing::Host, 62_500, 125_000, 0).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friends_shared_screen_through_the_server_stays_fresh_on_a_slow_relay() {
    assert_usable(&call(Way::Server, Sharing::Friend, 62_500, 125_000, 0).await);
}

/// The rate between two homes on 22 December. Nothing may be left out: every
/// picture builds on the one before, and the next key frame is seconds away.
async fn hears_in_time(way: Way) {
    let measured = measure(way, Sharing::Host, 62_500, 82_000, 0, true).await;
    let Measured { voice, video, reports, .. } = &measured;
    // The relay lets half a second through at once before it slows down, so the
    // first report is often above the limit. It helps when the one who shares,
    // who goes to three quarters of it, then sends less than now.
    let first = *reports.first().expect("no report");
    assert!(first >= 250 && first * 3 / 4 < 82_000 / 125, "{reports:?}");
    assert_eq!(video.ms.len(), video.sent, "pictures were left out");
    assert!(video.at(95) < 1500.0, "the picture is old");
    assert!(voice.ms.len() * 100 >= voice.sent * 98, "voice was lost");
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_shares_hears_about_a_queue_before_pictures_are_left_out() {
    hears_in_time(Way::Helper).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_shares_through_the_server_hears_about_a_queue_too() {
    hears_in_time(Way::Server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_reported_while_everything_fits() {
    let measured = measure(Way::Server, Sharing::Host, 62_500, 30_000, 20, true).await;
    assert!(measured.reports.len() <= 1, "{:?}", measured.reports);
    assert_eq!(measured.video.ms.len(), measured.video.sent, "pictures were left out");
}

/// A whole new picture takes 2.5 s here. It has to come through complete, or
/// the other end sees nothing and asks for the next one, for ever.
#[tokio::test(flavor = "multi_thread")]
async fn a_large_picture_gets_through_a_slow_relay_whole() {
    let measured = call(Way::Helper, Sharing::Host, 62_500, 13_200, 140).await;
    assert_eq!(measured.video.key_frame, 140, "the large picture is not whole");
    assert_eq!(measured.video.ms.len(), measured.video.sent, "pictures after it are missing");
    let voice = &measured.voice;
    assert!(voice.ms.len() * 100 >= voice.sent * 98, "voice was lost");
    assert!(voice.at(50) < 500.0 && voice.at(95) < 1500.0, "voice comes late");
}
