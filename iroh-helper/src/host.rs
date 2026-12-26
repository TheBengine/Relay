//! The host side: lets friends in over iroh and hands their traffic to the
//! community's restricted peer listener.
//!
//! A friend is identified by the key their connection proved, admitted by the
//! token in the invitation, and then reaches only what `policy` allows. The
//! community sees a friend as a private-network peer with an address the host
//! assigned, exactly as it does for Tailscale.
use crate::{
    media::{Framing, ShortBacklog},
    policy, protocol, turn::Turn, Network,
};
use anyhow::Result;
use bytes::Bytes;
use http_body_util::{combinators::BoxBody, BodyExt, Empty, Full};
use hyper::{
    body::Incoming,
    header::{HeaderName, HeaderValue},
    service::service_fn,
    Request, Response, StatusCode,
};
use hyper_util::{
    client::legacy::{connect::HttpConnector, Client},
    rt::{TokioExecutor, TokioIo, TokioTimer},
};
use iroh::{
    endpoint::{Connection, QuicTransportConfig, VarInt},
    Endpoint, EndpointAddr, EndpointId, SecretKey,
};
use std::{
    collections::HashMap,
    convert::Infallible,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{io::AsyncWriteExt, net::UdpSocket, sync::Semaphore, task::JoinHandle, time::timeout};

/// Friends connected at once, and streams each of them may have open.
const MAX_CONNECTIONS: usize = 64;
const MAX_STREAMS_PER_CONNECTION: u32 = 64;
/// A new connection must say hello within this long.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
/// Wrong tokens allowed per key before it is refused for a while.
const MAX_FAILURES: u32 = 5;
const FAILURE_WINDOW: Duration = Duration::from_secs(600);
/// The most voice a datagram may carry, as Relay's own limit.
const MAX_DATAGRAM: usize = 1500;

pub type Body = BoxBody<Bytes, hyper::Error>;

pub struct HostConfig {
    pub secret_key: SecretKey,
    /// Friends present this; only its digest is kept.
    pub token: String,
    /// The community's restricted peer listener on this PC.
    pub peer_port: u16,
    pub ingress_token: String,
    /// The community's voice port on this PC.
    pub udp_port: u16,
    pub media_udp_port: u16,
    pub network: Network,
}

pub struct HostService {
    endpoint: Endpoint,
    accept: JoinHandle<()>,
    turn: Option<Turn>,
    turning: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

struct Shared {
    token_digest: Mutex<[u8; 32]>,
    peer_port: u16,
    ingress_token: HeaderValue,
    udp_port: u16,
    media_udp_port: u16,
    media_slots: Arc<Semaphore>,
    connections: Arc<Semaphore>,
    failures: Mutex<HashMap<EndpointId, (u32, Instant)>>,
    client: Client<HttpConnector, Moving>,
    reports: Client<HttpConnector, Empty<Bytes>>,
}

impl HostService {
    pub async fn start(config: HostConfig) -> Result<Self> {
        anyhow::ensure!(
            protocol::valid_token(&config.token),
            "the admission token is not valid"
        );
        anyhow::ensure!(
            config.peer_port != 0 && config.udp_port != 0,
            "the community ports are required"
        );
        let ingress_token = HeaderValue::from_str(&config.ingress_token)
            .map_err(|_| anyhow::anyhow!("the ingress capability is not valid"))?;
        // A test on one computer has no two homes.
        let turn = (config.network != Network::Loopback).then(Turn::default);
        let endpoint = crate::bind(&config.network, Some(config.secret_key), true, turn.clone()).await?;
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(Duration::from_secs(5)));
        connector.set_nodelay(true);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(Duration::from_secs(30))
            .build(connector);
        let reports = Client::builder(TokioExecutor::new()).build(HttpConnector::new());
        let shared = Arc::new(Shared {
            token_digest: Mutex::new(protocol::digest(&config.token)),
            peer_port: config.peer_port,
            ingress_token,
            udp_port: config.udp_port,
            media_udp_port: config.media_udp_port,
            media_slots: Arc::new(Semaphore::new(128)),
            connections: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
            failures: Mutex::new(HashMap::new()),
            client,
            reports,
        });
        let accept = tokio::spawn(accept_loop(endpoint.clone(), shared.clone(), turn.clone()));
        let turning = turn.clone().map(|turn| tokio::spawn(turn.run(endpoint.clone())));
        Ok(Self {
            endpoint,
            accept,
            turn,
            turning,
            shared,
        })
    }

    /// The way for friends who are stuck on iroh's relay.
    pub fn turn(&self) -> Option<&Turn> {
        self.turn.as_ref()
    }

    pub fn endpoint_id(&self) -> EndpointId {
        self.endpoint.id()
    }

    /// The host's own address, with whatever the endpoint knows about itself.
    pub fn addr(&self) -> EndpointAddr {
        self.endpoint.addr()
    }

    /// The home relay once the endpoint has found one.
    pub fn relay_url(&self) -> Option<String> {
        self.endpoint
            .addr()
            .relay_urls()
            .next()
            .map(|url| url.to_string())
    }

    /// Waits until the endpoint is reachable through its relay, or gives up.
    pub async fn wait_online(&self, limit: Duration) -> bool {
        timeout(limit, self.endpoint.online()).await.is_ok()
    }

    /// Replaces the token. Friends who connect afterwards need the new one.
    pub fn set_token(&self, token: &str) -> Result<()> {
        anyhow::ensure!(
            protocol::valid_token(token),
            "the admission token is not valid"
        );
        *self.shared.token_digest.lock().unwrap() = protocol::digest(token);
        Ok(())
    }

    pub async fn stop(self) {
        self.accept.abort();
        if let Some(turning) = &self.turning {
            turning.abort();
        }
        self.endpoint.close().await;
    }
}

async fn accept_loop(endpoint: Endpoint, shared: Arc<Shared>, turn: Option<Turn>) {
    while let Some(incoming) = endpoint.accept().await {
        let Ok(permit) = shared.connections.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let (shared, turn) = (shared.clone(), turn.clone());
        tokio::spawn(async move {
            let _permit = permit;
            if let Ok(accepting) = incoming.accept() {
                if let Ok(connection) = accepting.await {
                    let _ = serve_connection(connection, shared, turn).await;
                }
            }
        });
    }
}

fn blocked(shared: &Shared, id: &EndpointId) -> bool {
    let mut failures = shared.failures.lock().unwrap();
    failures.retain(|_, (_, since)| since.elapsed() < FAILURE_WINDOW);
    failures
        .get(id)
        .is_some_and(|(count, _)| *count >= MAX_FAILURES)
}

fn note_failure(shared: &Shared, id: EndpointId) {
    let mut failures = shared.failures.lock().unwrap();
    if failures.len() >= 1024 && !failures.contains_key(&id) {
        return;
    }
    let entry = failures.entry(id).or_insert((0, Instant::now()));
    entry.0 += 1;
}

async fn serve_connection(connection: Connection, shared: Arc<Shared>, turn: Option<Turn>) -> Result<()> {
    let id = connection.remote_id();
    if blocked(&shared, &id) {
        connection.close(2u32.into(), b"too many wrong tokens");
        return Ok(());
    }
    // Nothing else is accepted until the hello has been checked.
    let admitted = timeout(HELLO_TIMEOUT, async {
        let (mut send, mut recv) = connection.accept_bi().await?;
        let token = protocol::read_hello(&mut recv).await.ok();
        let digest = *shared.token_digest.lock().unwrap();
        let accepted = token.is_some_and(|t| protocol::token_matches(&digest, &t));
        protocol::write_reply(&mut send, accepted).await.ok();
        send.finish().ok();
        Ok::<bool, anyhow::Error>(accepted)
    })
    .await;
    if !matches!(admitted, Ok(Ok(true))) {
        note_failure(&shared, id);
        // Let the friend read the refusal and close first; then make sure it is closed.
        let _ = timeout(Duration::from_millis(500), connection.closed()).await;
        connection.close(1u32.into(), b"not admitted");
        return Ok(());
    }
    let peer_ip = policy::synthetic_peer_ip(id.as_bytes());
    let voice = tokio::spawn(voice_bridge(connection.clone(), shared.udp_port));
    if let Some(turn) = turn {
        tokio::spawn(crate::turn::watch(connection.clone(), turn));
    }
    let streams = Arc::new(Semaphore::new(MAX_STREAMS_PER_CONNECTION as usize));
    loop {
        let (send, recv) = match connection.accept_bi().await {
            Ok(pair) => pair,
            Err(_) => break,
        };
        let Ok(permit) = streams.clone().try_acquire_owned() else {
            // More streams than allowed: the extra one is simply not served.
            drop((send, recv));
            continue;
        };
        let shared = shared.clone();
        let connection = connection.clone();
        tokio::spawn(async move {
            let _permit = permit;
            serve_http(send, recv, shared, peer_ip, connection).await;
        });
    }
    voice.abort();
    Ok(())
}

async fn serve_http(
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
    shared: Arc<Shared>,
    peer_ip: Ipv4Addr,
    connection: Connection,
) {
    let io = TokioIo::new(tokio::io::join(recv, send));
    let service = service_fn(move |request| {
        let shared = shared.clone();
        let connection = connection.clone();
        async move { Ok::<_, Infallible>(forward(request, &shared, peer_ip, connection).await) }
    });
    let mut http = hyper::server::conn::http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(15))
        .max_buf_size(64 * 1024)
        .keep_alive(true);
    let _ = http.serve_connection(io, service).with_upgrades().await;
}

/// Tells the server that pictures wait for this friend.
pub(crate) struct TellServer {
    shared: Arc<Shared>,
    peer_ip: Ipv4Addr,
}

impl TellServer {
    /// The friend gets `kbit` thousand bits per second. True if whoever shares
    /// hears about it; an older server does not know this request.
    pub(crate) async fn behind(&self, kbit: u32) -> bool {
        // `relay_protocol::VIEWER_BEHIND_PATH`
        let url = format!("http://127.0.0.1:{}/api/rtc/behind?kbit={kbit}", self.shared.peer_port);
        let request = Request::post(url)
            .header("x-relay-network-ingress", self.shared.ingress_token.clone())
            .header("x-relay-network-peer", self.peer_ip.to_string())
            .body(Empty::new());
        let Ok(request) = request else { return false };
        let answer = timeout(Duration::from_secs(2), self.shared.reports.request(request)).await;
        matches!(answer, Ok(Ok(answer)) if answer.status() == StatusCode::NO_CONTENT)
    }
}

/// How long a request may wait for its answer after its last byte came. It is
/// longer than the server's own limit for a file that stands still (60 s), so
/// that the friend gets the server's words.
const UPSTREAM_STALL: Duration = Duration::from_secs(75);

/// A friend's request body that notes when its last part came.
struct Moving {
    body: Incoming,
    moved: Arc<Mutex<tokio::time::Instant>>,
}

impl hyper::body::Body for Moving {
    type Data = Bytes;
    type Error = hyper::Error;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Bytes>, hyper::Error>>> {
        let frame = std::pin::Pin::new(&mut self.body).poll_frame(cx);
        if frame.is_ready() {
            *self.moved.lock().unwrap() = tokio::time::Instant::now();
        }
        frame
    }
    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }
    fn size_hint(&self) -> hyper::body::SizeHint {
        self.body.size_hint()
    }
}

/// `None` once nothing has moved for `stall`. The whole time does not count: a
/// large file needs minutes on a slow connection.
async fn while_it_moves<T>(
    work: impl std::future::Future<Output = T>,
    moved: &Mutex<tokio::time::Instant>,
    stall: Duration,
) -> Option<T> {
    tokio::pin!(work);
    loop {
        let until = *moved.lock().unwrap() + stall;
        if until <= tokio::time::Instant::now() {
            return None;
        }
        if let Ok(done) = tokio::time::timeout_at(until, &mut work).await {
            return Some(done);
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn only_time_without_progress_ends_a_request() {
    let now = tokio::time::Instant::now;
    let stall = Duration::from_millis(200);
    let moved = Mutex::new(now());
    let slow = async {
        for _ in 0..8 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            *moved.lock().unwrap() = now();
        }
        "done"
    };
    assert_eq!(while_it_moves(slow, &moved, stall).await, Some("done"));
    assert_eq!(while_it_moves(std::future::pending::<()>(), &moved, stall).await, None);
}

fn plain(status: StatusCode, text: &'static str) -> Response<Body> {
    let mut response = Response::new(
        Full::new(Bytes::from_static(text.as_bytes()))
            .map_err(|never| match never {})
            .boxed(),
    );
    *response.status_mut() = status;
    response
}

async fn forward(
    mut request: Request<Incoming>,
    shared: &Arc<Shared>,
    peer_ip: Ipv4Addr,
    connection: Connection,
) -> Response<Body> {
    if request.uri().path() == crate::media::PATH {
        return crate::media::handle(
            request,
            shared.media_udp_port,
            shared.media_slots.clone(),
            connection,
            TellServer { shared: shared.clone(), peer_ip },
        )
        .await;
    }
    if !policy::request_allowed(request.method(), request.uri(), request.headers()) {
        return plain(StatusCode::FORBIDDEN, "Not available");
    }
    let video = request.uri().path() == crate::media::SERVER_PATH;
    let upgrading = policy::is_upgrade(request.headers());
    let client_upgrade = upgrading.then(|| hyper::upgrade::on(&mut request));
    let (parts, body) = request.into_parts();
    let path = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let Ok(uri) = format!("http://127.0.0.1:{}{path}", shared.peer_port).parse::<hyper::Uri>()
    else {
        return plain(StatusCode::BAD_REQUEST, "Not available");
    };
    let moved = Arc::new(Mutex::new(tokio::time::Instant::now()));
    let mut upstream = Request::new(Moving { body, moved: moved.clone() });
    *upstream.method_mut() = parts.method;
    *upstream.uri_mut() = uri;
    *upstream.headers_mut() = policy::forwardable_headers(&parts.headers);
    upstream.headers_mut().insert(
        hyper::header::HOST,
        HeaderValue::from_str(&format!("127.0.0.1:{}", shared.peer_port)).unwrap(),
    );
    upstream.headers_mut().insert(
        HeaderName::from_static("x-relay-network-ingress"),
        shared.ingress_token.clone(),
    );
    upstream.headers_mut().insert(
        HeaderName::from_static("x-relay-network-peer"),
        HeaderValue::from_str(&peer_ip.to_string()).unwrap(),
    );
    let Some(Ok(mut response)) =
        while_it_moves(shared.client.request(upstream), &moved, UPSTREAM_STALL).await
    else {
        return plain(StatusCode::BAD_GATEWAY, "Connection unavailable");
    };
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        if let Some(client_upgrade) = client_upgrade {
            let server_upgrade = hyper::upgrade::on(&mut response);
            tokio::spawn(async move {
                let (Ok(client), Ok(server)) = (client_upgrade.await, server_upgrade.await) else {
                    return;
                };
                let (mut client, mut server) = (TokioIo::new(client), TokioIo::new(server));
                if !video {
                    let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                    return;
                }
                let (from_client, mut to_client) = tokio::io::split(client);
                let (from_server, to_server) = tokio::io::split(server);
                let backlog = ShortBacklog::told(connection);
                let (tell, behind) = tokio::sync::mpsc::channel(1);
                tokio::select! {
                    _ = crate::media::pass_back(from_client, to_server, behind) => {},
                    _ = crate::media::pass_on(from_server, &mut to_client, Framing::WebSocket, backlog, Some(&tell)) => {},
                }
                let _ = to_client.shutdown().await;
            });
        }
    }
    response.map(|body| body.boxed())
}

/// Carries voice datagrams between a friend and the community's voice port.
/// The community sees one local socket per friend, as it does for Tailscale.
async fn voice_bridge(connection: Connection, udp_port: u16) {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await else {
        return;
    };
    if socket
        .connect((Ipv4Addr::LOCALHOST, udp_port))
        .await
        .is_err()
    {
        return;
    }
    let socket = Arc::new(socket);
    let outgoing = {
        let socket = socket.clone();
        let connection = connection.clone();
        tokio::spawn(async move {
            let mut buffer = vec![0u8; MAX_DATAGRAM + 1];
            let mut drops = crate::DatagramDrops::default();
            loop {
                let Ok(length) = socket.recv(&mut buffer).await else {
                    crate::after_udp_error().await;
                    continue;
                };
                if length > MAX_DATAGRAM {
                    continue;
                }
                // Too large for this path: the packet is dropped, never split.
                drops.record(
                    connection
                        .send_datagram(Bytes::copy_from_slice(&buffer[..length]))
                        .is_err(),
                );
            }
        })
    };
    while let Ok(datagram) = connection.read_datagram().await {
        if datagram.len() <= MAX_DATAGRAM {
            let _ = socket.send(&datagram).await;
        }
    }
    outgoing.abort();
}

/// Bytes QUIC may hold for one friend; `media` lowers it while it sends pictures.
pub(crate) const SEND_WINDOW: u64 = 10_000_000;

pub fn transport() -> QuicTransportConfig {
    QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(MAX_STREAMS_PER_CONNECTION + 1))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .send_window(SEND_WINDOW)
        .congestion_controller_factory(Arc::new(crate::calm::Calm))
        .datagram_send_buffer_size(crate::VOICE_SEND_BUFFER_BYTES)
        .datagram_receive_buffer_size(Some(crate::VOICE_RECEIVE_BUFFER_BYTES))
        .build()
}
