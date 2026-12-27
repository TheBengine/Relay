//! A way between two homes which cannot reach each other: a TURN server
//! (RFC 8656) lends the host a public address, and friends send to that.
//!
//! Only the host talks TURN. To a friend the borrowed address is one more of
//! the host's own, found and tried by iroh like any other, so a friend needs
//! nothing new. The TURN server passes QUIC packets on and cannot read them.
//!
//! An address is only borrowed while a friend is stuck on iroh's relay, so
//! homes which can reach each other never come to depend on it.
use bytes::Bytes;
use iroh::{
    endpoint::transports::{CustomEndpoint, CustomSender, CustomTransport, RecvInfo, Transmit},
    Endpoint,
};
use iroh_base::CustomAddr;
use md5::{Digest, Md5};
use ring::hmac;
use serde::Deserialize;
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::{
    net::UdpSocket,
    sync::{mpsc, Notify},
    time::timeout,
};

/// Marks these addresses inside this program; it never leaves it.
const TRANSPORT: u64 = 0x52_4c_54_55;
const MAX_PACKET: usize = 1600;
/// Packets waiting for QUIC at most. More are lost, as on any network.
const WAITING: usize = 2048;
/// Permissions last five minutes and channels ten (RFC 8656, 9 and 12).
const RENEW_PERMISSION: Duration = Duration::from_secs(240);
const RENEW_CHANNEL: Duration = Duration::from_secs(500);
const LIFETIME: u32 = 600;
/// A friend is let through this long after the last packet or probe to them.
const REMEMBER: Duration = Duration::from_secs(600);
/// The TURN server allows five new addresses a second.
const NEW_ADDRESSES_A_ROUND: usize = 4;
const FIRST_CHANNEL: u16 = 0x4000;
const LAST_CHANNEL: u16 = 0x4fff;
/// How long a friend must be on iroh's relay: a direct path takes a second or two.
pub(crate) const STUCK: Duration = Duration::from_secs(4);
/// The address is given back when nobody used it for this long.
const UNUSED: Duration = Duration::from_secs(120);
/// Friends' packets which are still on their way come this long at most.
const LEAVING: Duration = Duration::from_millis(500);
/// A server that is silent this long while we send is asked whether it is there,
/// and given up when it does not answer. iroh alone takes far longer to leave.
const SILENT: Duration = Duration::from_millis(700);
const GONE: Duration = Duration::from_millis(1500);

/// What a TURN server wants to know. The password is never printed.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    /// `host:port`, reached over UDP.
    pub address: String,
    pub username: String,
    pub password: String,
    /// The sign-in works this long after it was handed over.
    pub valid_secs: u64,
    /// No more than this goes through it, both ways together. A further server
    /// adds its own.
    pub most_bytes: u64,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server").field("address", &self.address).finish_non_exhaustive()
    }
}

impl Server {
    pub fn valid(&self) -> bool {
        let text = |text: &str, most| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_graphic());
        text(&self.address, 260) && self.address.contains(':') && text(&self.username, 508) && text(&self.password, 256)
    }
}

// STUN messages, RFC 8489.
const COOKIE: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];
const BINDING: u16 = 0x001;
const ALLOCATE: u16 = 0x003;
const REFRESH: u16 = 0x004;
const SEND: u16 = 0x016;
const DATA: u16 = 0x017;
const PERMISSION: u16 = 0x008;
const CHANNEL: u16 = 0x009;
const SUCCESS: u16 = 0x100;
const A_USERNAME: u16 = 0x0006;
const A_INTEGRITY: u16 = 0x0008;
const A_ERROR: u16 = 0x0009;
const A_CHANNEL: u16 = 0x000c;
const A_LIFETIME: u16 = 0x000d;
const A_PEER: u16 = 0x0012;
const A_DATA: u16 = 0x0013;
const A_REALM: u16 = 0x0014;
const A_NONCE: u16 = 0x0015;
const A_RELAYED: u16 = 0x0016;
const A_TRANSPORT: u16 = 0x0019;

type Transaction = [u8; 12];

struct Message(Vec<u8>);

impl Message {
    fn new(kind: u16, id: &Transaction) -> Self {
        let mut bytes = Vec::with_capacity(256);
        bytes.extend_from_slice(&kind.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(&COOKIE);
        bytes.extend_from_slice(id);
        Self(bytes)
    }
    fn length(&mut self, length: usize) {
        self.0[2..4].copy_from_slice(&(length as u16).to_be_bytes());
    }
    fn add(mut self, kind: u16, value: &[u8]) -> Self {
        self.0.extend_from_slice(&kind.to_be_bytes());
        self.0.extend_from_slice(&(value.len() as u16).to_be_bytes());
        self.0.extend_from_slice(value);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        self.length(self.0.len() - 20);
        self
    }
    fn peer(self, peer: SocketAddrV4) -> Self {
        let mut value = vec![0, 1];
        value.extend(peer.port().to_be_bytes().iter().zip(COOKIE).map(|(a, b)| a ^ b));
        value.extend(peer.ip().octets().iter().zip(COOKIE).map(|(a, b)| a ^ b));
        self.add(A_PEER, &value)
    }
    fn sign(mut self, key: &[u8]) -> Vec<u8> {
        // The length counts the signature, which covers all before it.
        self.length(self.0.len() - 20 + 24);
        let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key), &self.0);
        self.add(A_INTEGRITY, tag.as_ref()).0
    }
}

struct Parsed<'a> {
    kind: u16,
    id: Transaction,
    attributes: Vec<(u16, &'a [u8])>,
    /// Where the signature starts, if there is one. What follows is not covered.
    signed: Option<usize>,
}

fn parse(bytes: &[u8]) -> Option<Parsed<'_>> {
    if bytes.len() < 20 || bytes[0] >> 6 != 0 || bytes[4..8] != COOKIE {
        return None;
    }
    let number = |at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);
    let end = 20 + usize::from(number(2));
    if end > bytes.len() {
        return None;
    }
    let (mut at, mut attributes, mut signed) = (20, Vec::new(), None);
    while at + 4 <= end {
        let (kind, length) = (number(at), usize::from(number(at + 2)));
        let value = bytes.get(at + 4..at + 4 + length).filter(|_| at + 4 + length <= end)?;
        attributes.push((kind, value));
        if kind == A_INTEGRITY {
            signed = Some(at);
            break;
        }
        at += 4 + length.next_multiple_of(4);
    }
    Some(Parsed { kind: number(0), id: bytes[8..20].try_into().unwrap(), attributes, signed })
}

impl<'a> Parsed<'a> {
    fn get(&self, kind: u16) -> Option<&'a [u8]> {
        self.attributes.iter().find(|(this, _)| *this == kind).map(|(_, value)| *value)
    }
    fn address(&self, kind: u16) -> Option<SocketAddrV4> {
        let value = self.get(kind).filter(|value| value.len() == 8 && value[1] == 1)?;
        let plain: Vec<u8> = value[2..4].iter().zip(COOKIE).chain(value[4..].iter().zip(COOKIE)).map(|(a, b)| a ^ b).collect();
        Some(SocketAddrV4::new(
            Ipv4Addr::new(plain[2], plain[3], plain[4], plain[5]),
            u16::from_be_bytes([plain[0], plain[1]]),
        ))
    }
    fn error(&self) -> u16 {
        self.get(A_ERROR).filter(|value| value.len() >= 4).map_or(0, |value| u16::from(value[2] & 7) * 100 + u16::from(value[3]))
    }
    fn proved(&self, bytes: &[u8], key: &[u8]) -> bool {
        let (Some(at), Some(tag)) = (self.signed, self.get(A_INTEGRITY)) else { return false };
        let mut covered = bytes[..at].to_vec();
        covered[2..4].copy_from_slice(&((at - 20 + 24) as u16).to_be_bytes());
        hmac::verify(&hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key), &covered, tag).is_ok()
    }
}

#[derive(Clone)]
struct Login {
    username: String,
    realm: Vec<u8>,
    nonce: Vec<u8>,
    key: Vec<u8>,
}

/// The borrowed address and the friends who use it.
struct Allocation {
    /// The `address` of its `Server`.
    station: String,
    socket: UdpSocket,
    relayed: SocketAddrV4,
    login: Mutex<Login>,
    channels: RwLock<HashMap<SocketAddrV4, u16>>,
    friends: Mutex<HashMap<SocketAddrV4, Instant>>,
    answers: Mutex<HashMap<Transaction, mpsc::Sender<Vec<u8>>>>,
    /// When the server last sent anything at all.
    heard: Mutex<Instant>,
}

#[derive(Default)]
struct Shared {
    now: RwLock<Option<Arc<Allocation>>>,
    wanted: Notify,
    given_back: Notify,
    /// Every friend is to leave the borrowed address now.
    leave: Notify,
    /// Somebody is stuck and there is no server to ask.
    missing: AtomicBool,
    bytes: AtomicU64,
    /// Where `bytes` must stop, and where the next server is asked for.
    most: AtomicU64,
    /// The end begins a little earlier, so that friends change over in peace.
    end: AtomicU64,
    soon: AtomicU64,
}

impl Shared {
    fn left(&self) -> u64 {
        self.most.load(Ordering::Acquire).saturating_sub(self.bytes.load(Ordering::Acquire))
    }
    /// Counts a packet. Near the end the address is given back.
    fn count(&self, data: usize) {
        let bytes = data as u64 + HEADERS;
        let before = self.bytes.fetch_add(bytes, Ordering::AcqRel);
        let end = self.end.load(Ordering::Acquire);
        if before < end && before + bytes >= end {
            self.given_back.notify_one();
        }
    }
}

/// A TURN server is paid by what it sends: the packet and its headers.
const HEADERS: u64 = 40;

fn number<const N: usize>() -> io::Result<[u8; N]> {
    crate::token::random_bytes().map_err(io::Error::other)
}

impl Allocation {
    /// Borrows an address. The first request is refused and says how to sign.
    async fn open(server: &Server) -> io::Result<Self> {
        let address = tokio::net::lookup_host(&server.address)
            .await?
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| io::Error::other("the TURN server has no IPv4 address"))?;
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
        socket.connect(address).await?;
        // A key frame comes at once, and Windows by default holds only 64 KB of it.
        let _ = socket2::SockRef::from(&socket).set_recv_buffer_size(1024 * 1024);
        let mut login: Option<Login> = None;
        for _ in 0..3 {
            let id = number()?;
            let mut message = Message::new(ALLOCATE, &id)
                .add(A_TRANSPORT, &[17, 0, 0, 0])
                .add(A_LIFETIME, &LIFETIME.to_be_bytes());
            let bytes = match &login {
                Some(login) => {
                    message = message.add(A_USERNAME, login.username.as_bytes()).add(A_REALM, &login.realm).add(A_NONCE, &login.nonce);
                    message.sign(&login.key)
                }
                None => message.0,
            };
            let mut buffer = [0; MAX_PACKET];
            let mut size = None;
            for wait in [250, 500, 1000, 2000] {
                socket.send(&bytes).await?;
                let answer = async {
                    loop {
                        let size = socket.recv(&mut buffer).await?;
                        if parse(&buffer[..size]).is_some_and(|answer| answer.id == id) {
                            return Ok::<_, io::Error>(size);
                        }
                    }
                };
                if let Ok(answered) = timeout(Duration::from_millis(wait), answer).await {
                    size = Some(answered?);
                    break;
                }
            }
            let size = size.ok_or_else(|| io::Error::other("the TURN server does not answer"))?;
            let answer = parse(&buffer[..size]).unwrap();
            if answer.kind == ALLOCATE | SUCCESS {
                let login = login.filter(|login| answer.proved(&buffer[..size], &login.key));
                let (Some(login), Some(relayed)) = (login, answer.address(A_RELAYED)) else {
                    return Err(io::Error::other("the TURN server's answer is not valid"));
                };
                return Ok(Self {
                    station: server.address.clone(),
                    socket,
                    relayed,
                    login: Mutex::new(login),
                    channels: RwLock::default(),
                    friends: Mutex::default(),
                    answers: Mutex::default(),
                    heard: Mutex::new(Instant::now()),
                });
            }
            let (Some(realm), Some(nonce), 401 | 438) = (answer.get(A_REALM), answer.get(A_NONCE), answer.error()) else {
                return Err(io::Error::other(format!("the TURN server refused: {}", answer.error())));
            };
            let mut key = Md5::new();
            for part in [server.username.as_bytes(), b":", realm, b":", server.password.as_bytes()] {
                key.update(part);
            }
            login = Some(Login {
                username: server.username.clone(),
                realm: realm.to_vec(),
                nonce: nonce.to_vec(),
                key: key.finalize().to_vec(),
            });
        }
        Err(io::Error::other("the TURN server did not accept the sign-in"))
    }

    /// Asks for something; `receive` runs meanwhile and hands over the answer.
    async fn ask(&self, kind: u16, fill: impl Fn(Message) -> Message) -> io::Result<()> {
        for _ in 0..2 {
            let id = number()?;
            let (login, (tell, mut answer)) = (self.login.lock().unwrap().clone(), mpsc::channel(1));
            let bytes = fill(Message::new(kind, &id))
                .add(A_USERNAME, login.username.as_bytes())
                .add(A_REALM, &login.realm)
                .add(A_NONCE, &login.nonce)
                .sign(&login.key);
            self.answers.lock().unwrap().insert(id, tell);
            let mut came = None;
            for wait in [250, 500, 1000, 2000] {
                let _ = self.socket.send(&bytes).await;
                if let Ok(Some(bytes)) = timeout(Duration::from_millis(wait), answer.recv()).await {
                    came = Some(bytes);
                    break;
                }
            }
            self.answers.lock().unwrap().remove(&id);
            let bytes = came.ok_or_else(|| io::Error::other("the TURN server does not answer"))?;
            let answer = parse(&bytes).ok_or_else(|| io::Error::other("the TURN server's answer is not valid"))?;
            if answer.kind == kind | SUCCESS {
                return if answer.proved(&bytes, &login.key) { Ok(()) } else { Err(io::Error::other("the TURN server's answer is not signed")) };
            }
            match (answer.error(), answer.get(A_NONCE)) {
                // The nonce is too old. A new one comes with the refusal.
                (438, Some(nonce)) => self.login.lock().unwrap().nonce = nonce.to_vec(),
                (error, _) => return Err(io::Error::other(format!("the TURN server refused: {error}"))),
            }
        }
        Err(io::Error::other("the TURN server refused twice"))
    }

    /// Passes packets from friends on to QUIC and answers to `ask`.
    async fn receive(&self, shared: &Shared, to: &mpsc::Sender<(SocketAddrV4, Bytes)>) {
        let mut buffer = [0; MAX_PACKET + 64];
        let mut peers: HashMap<u16, SocketAddrV4> = HashMap::new();
        loop {
            let Ok(size) = self.socket.recv(&mut buffer).await else {
                crate::after_udp_error().await;
                continue;
            };
            *self.heard.lock().unwrap() = Instant::now();
            let bytes = &buffer[..size];
            let (peer, data) = if size >= 4 && bytes[0] >> 6 == 1 {
                let channel = u16::from_be_bytes([bytes[0], bytes[1]]);
                let length = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
                if !peers.contains_key(&channel) {
                    peers = self.channels.read().unwrap().iter().map(|(peer, channel)| (*channel, *peer)).collect();
                }
                let (Some(peer), Some(data)) = (peers.get(&channel), bytes.get(4..4 + length)) else { continue };
                (*peer, data)
            } else {
                let Some(message) = parse(bytes) else { continue };
                if message.kind != DATA {
                    if message.kind & 0x100 != 0 {
                        if let Some(tell) = self.answers.lock().unwrap().get(&message.id) {
                            let _ = tell.try_send(bytes.to_vec());
                        }
                    }
                    continue;
                }
                let (Some(peer), Some(data)) = (message.address(A_PEER), message.get(A_DATA)) else { continue };
                (peer, data)
            };
            shared.count(data.len());
            let _ = to.try_send((peer, Bytes::copy_from_slice(data)));
        }
    }

    /// Lets friends through and keeps the address, until it is unused or lost.
    async fn keep(&self) -> io::Result<()> {
        let (mut permitted, mut bound) = (HashMap::<Ipv4Addr, Instant>::new(), HashMap::<SocketAddrV4, Instant>::new());
        let (mut refreshed, mut next) = (Instant::now(), FIRST_CHANNEL);
        let opened = Instant::now();
        let mut doubted: Option<Instant> = None;
        let mut round = tokio::time::interval(Duration::from_millis(100));
        round.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            round.tick().await;
            if refreshed.elapsed() > Duration::from_secs(LIFETIME as u64 / 2) {
                self.ask(REFRESH, |message| message.add(A_LIFETIME, &LIFETIME.to_be_bytes())).await?;
                refreshed = Instant::now();
            }
            let friends: Vec<(SocketAddrV4, Instant)> = self.friends.lock().unwrap().iter().map(|(a, b)| (*a, *b)).collect();
            let used = friends.iter().map(|(_, last)| *last).max().unwrap_or(opened);
            if used.elapsed() > UNUSED {
                return Ok(());
            }
            let heard = *self.heard.lock().unwrap();
            if heard >= used || heard.elapsed() < SILENT {
                doubted = None;
            } else {
                if doubted.get_or_insert_with(Instant::now).elapsed() > GONE {
                    return Err(io::Error::other("the TURN server no longer answers"));
                }
                // Needs no sign-in; any answer will do.
                let _ = self.socket.send(&Message::new(BINDING, &number()?).0).await;
            }
            let due: Vec<Ipv4Addr> = iroh::outside::sent_to(REMEMBER)
                .into_iter()
                .chain(friends.iter().filter(|(_, last)| last.elapsed() < REMEMBER).map(|(friend, _)| *friend.ip()))
                .filter(|ip| permitted.get(ip).is_none_or(|at| at.elapsed() > RENEW_PERMISSION))
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .take(NEW_ADDRESSES_A_ROUND)
                .collect();
            for ip in &due {
                // One the server refuses must not take the others with it.
                let _ = self.ask(PERMISSION, |message| message.peer(SocketAddrV4::new(*ip, 0))).await;
                permitted.insert(*ip, Instant::now());
            }
            for (friend, last) in friends {
                if last.elapsed() > REMEMBER || bound.get(&friend).is_some_and(|at| at.elapsed() < RENEW_CHANNEL) {
                    continue;
                }
                let known = self.channels.read().unwrap().get(&friend).copied();
                let channel = match known {
                    Some(channel) => channel,
                    None if next <= LAST_CHANNEL => {
                        next += 1;
                        next - 1
                    }
                    None => continue,
                };
                let asked = self
                    .ask(CHANNEL, |message| message.add(A_CHANNEL, &[(channel >> 8) as u8, channel as u8, 0, 0]).peer(friend))
                    .await;
                bound.insert(friend, Instant::now());
                match asked {
                    Ok(()) => self.channels.write().unwrap().insert(friend, channel),
                    Err(_) => self.channels.write().unwrap().remove(&friend),
                };
            }
        }
    }

    /// Gives the address back, so that nothing more is passed on to us. Said a
    /// few times, because nobody listens for the answer any more.
    async fn close(&self) {
        let login = self.login.lock().unwrap().clone();
        for _ in 0..3 {
            let Ok(id) = number() else { return };
            let bytes = Message::new(REFRESH, &id)
                .add(A_LIFETIME, &[0; 4])
                .add(A_USERNAME, login.username.as_bytes())
                .add(A_REALM, &login.realm)
                .add(A_NONCE, &login.nonce)
                .sign(&login.key);
            let _ = self.socket.send(&bytes).await;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn frame(&self, friend: SocketAddrV4, data: &[u8]) -> Vec<u8> {
        if let Some(channel) = self.channels.read().unwrap().get(&friend) {
            let mut bytes = Vec::with_capacity(4 + data.len());
            bytes.extend_from_slice(&channel.to_be_bytes());
            bytes.extend_from_slice(&(data.len() as u16).to_be_bytes());
            bytes.extend_from_slice(data);
            return bytes;
        }
        // Rare, only until the friend has a channel.
        Message::new(SEND, &number().unwrap_or_default()).peer(friend).add(A_DATA, data).0
    }
}

fn custom(friend: SocketAddrV4) -> CustomAddr {
    let mut bytes = friend.ip().octets().to_vec();
    bytes.extend_from_slice(&friend.port().to_be_bytes());
    CustomAddr::from((TRANSPORT, &bytes[..]))
}

fn friend(address: &CustomAddr) -> Option<SocketAddrV4> {
    let data: &[u8; 6] = address.data().try_into().ok().filter(|_| address.id() == TRANSPORT)?;
    Some(SocketAddrV4::new(Ipv4Addr::new(data[0], data[1], data[2], data[3]), u16::from_be_bytes([data[4], data[5]])))
}

type Packets = mpsc::Receiver<(SocketAddrV4, Bytes)>;

/// What iroh gets when the host's endpoint starts, and what drives it later.
#[derive(Clone)]
pub struct Turn {
    shared: Arc<Shared>,
    to: mpsc::Sender<(SocketAddrV4, Bytes)>,
    packets: Arc<Mutex<Option<Packets>>>,
    server: Arc<Mutex<Option<(Server, Instant)>>>,
}

impl std::fmt::Debug for Turn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Turn")
    }
}

impl Default for Turn {
    fn default() -> Self {
        let (to, packets) = mpsc::channel(WAITING);
        Self { shared: Arc::default(), to, packets: Arc::new(Mutex::new(Some(packets))), server: Arc::default() }
    }
}

impl Turn {
    /// The server for the next address, which also lets that much more through.
    /// The same one stays in use; for another one friends change over at once,
    /// because what one server may carry must not go through the other.
    /// None gives the address back.
    pub fn set_server(&self, server: Option<Server>) {
        let shared = &self.shared;
        let Some(server) = server else {
            self.server.lock().unwrap().take();
            shared.most.store(0, Ordering::Release);
            shared.end.store(0, Ordering::Release);
            shared.given_back.notify_one();
            return;
        };
        let most = server.most_bytes;
        let in_use = self.station();
        let before = self.server.lock().unwrap().replace((server.clone(), Instant::now())).map(|(before, _)| before.address);
        let same = in_use.as_ref().or(before.as_ref()).is_none_or(|station| *station == server.address);
        let new = shared.bytes.load(Ordering::Acquire) + if same { shared.left() } else { 0 } + most;
        shared.most.store(new, Ordering::Release);
        shared.end.store(new - (most / 20).min(50_000_000), Ordering::Release);
        shared.soon.store(new - most / 2, Ordering::Release);
        let change = in_use.is_some() && !same;
        if change {
            shared.given_back.notify_one();
        }
        if shared.missing.swap(false, Ordering::AcqRel) || change {
            shared.wanted.notify_one();
        }
    }
    fn server(&self) -> Option<Server> {
        if self.shared.bytes.load(Ordering::Acquire) >= self.shared.end.load(Ordering::Acquire) {
            return None;
        }
        let server = self.server.lock().unwrap();
        server.as_ref().filter(|(server, since)| since.elapsed().as_secs() < server.valid_secs).map(|(server, _)| server.clone())
    }
    fn in_use(&self) -> bool {
        self.shared.now.read().unwrap().is_some()
    }
    /// The `address` of the server whose address is borrowed now.
    pub fn station(&self) -> Option<String> {
        self.shared.now.read().unwrap().as_ref().map(|now| now.station.clone())
    }
    /// A friend is stuck on iroh's relay.
    pub fn want(&self) {
        if self.in_use() {
            return;
        }
        if self.server().is_some() {
            self.shared.wanted.notify_one();
        } else {
            self.shared.missing.store(true, Ordering::Release);
        }
    }
    /// `set_server` would help: a friend is stuck, or half of the last is used.
    pub fn missing(&self) -> bool {
        self.shared.missing.load(Ordering::Acquire)
            || self.in_use() && self.shared.bytes.load(Ordering::Acquire) >= self.shared.soon.load(Ordering::Acquire)
    }
    /// Borrows an address whenever one is wanted and offers it as the endpoint's.
    pub async fn run(self, endpoint: Endpoint) {
        loop {
            self.shared.wanted.notified().await;
            let Some(server) = self.server() else { continue };
            // An old word to give back is not about this one.
            let _ = timeout(Duration::ZERO, self.shared.given_back.notified()).await;
            iroh::outside::watch(true);
            let ended = match Allocation::open(&server).await {
                Ok(allocation) => {
                    let allocation = Arc::new(allocation);
                    let address = SocketAddr::V4(allocation.relayed);
                    *self.shared.now.write().unwrap() = Some(allocation.clone());
                    // The first permissions are on their way before friends try.
                    endpoint.add_external_addr(address).await;
                    let ended = tokio::select! {
                        ended = allocation.keep() => ended,
                        _ = allocation.receive(&self.shared, &self.to) => Ok(()),
                        _ = self.shared.given_back.notified() => Ok(()),
                    };
                    endpoint.remove_external_addr(&address).await;
                    self.shared.leave.notify_waiters();
                    let _ = timeout(LEAVING, allocation.receive(&self.shared, &self.to)).await;
                    self.shared.now.write().unwrap().take();
                    allocation.close().await;
                    ended
                }
                Err(error) => Err(error),
            };
            iroh::outside::watch(false);
            if let Err(error) = ended {
                // The next one is a new one, perhaps of another station. One that
                // came in the meantime stays.
                self.server.lock().unwrap().take_if(|(now, _)| *now == server);
                eprintln!("the way through a TURN server ended: {error}");
                tokio::time::sleep(Duration::from_secs(15)).await;
            }
        }
    }
}

impl CustomTransport for Turn {
    fn bind(&self) -> io::Result<Box<dyn CustomEndpoint>> {
        let packets = self.packets.lock().unwrap().take().ok_or_else(|| io::Error::other("already in use"))?;
        Ok(Box::new(Receiving { packets, shared: self.shared.clone(), addresses: n0_watcher::Watchable::new(Vec::new()) }))
    }
}

struct Receiving {
    packets: Packets,
    shared: Arc<Shared>,
    /// None: friends hear of the borrowed address as an ordinary one.
    addresses: n0_watcher::Watchable<Vec<CustomAddr>>,
}

impl std::fmt::Debug for Receiving {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Turn")
    }
}

impl CustomEndpoint for Receiving {
    fn watch_local_addrs(&self) -> n0_watcher::Direct<Vec<CustomAddr>> {
        self.addresses.watch()
    }
    fn create_sender(&self) -> Arc<dyn CustomSender> {
        Arc::new(Sending(self.shared.clone()))
    }
    fn poll_recv(
        &mut self,
        cx: &mut Context,
        buffers: &mut [io::IoSliceMut<'_>],
        metas: &mut [noq_udp::RecvMeta],
        infos: &mut [RecvInfo],
    ) -> Poll<io::Result<usize>> {
        let mut count = 0;
        while count < buffers.len() {
            match self.packets.poll_recv(cx) {
                Poll::Ready(Some((from, data))) => {
                    if data.is_empty() || data.len() > buffers[count].len() {
                        continue;
                    }
                    buffers[count][..data.len()].copy_from_slice(&data);
                    metas[count].len = data.len();
                    metas[count].stride = data.len();
                    metas[count].ecn = None;
                    metas[count].dst_ip = None;
                    infos[count] = RecvInfo::new(custom(from), None);
                    count += 1;
                }
                Poll::Ready(None) | Poll::Pending => break,
            }
        }
        if count == 0 { Poll::Pending } else { Poll::Ready(Ok(count)) }
    }
}

struct Sending(Arc<Shared>);

impl std::fmt::Debug for Sending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Turn")
    }
}

impl CustomSender for Sending {
    fn is_valid_send_addr(&self, address: &CustomAddr) -> bool {
        friend(address).is_some()
    }
    fn poll_send(&self, cx: &mut Context, to: &CustomAddr, _from: Option<&CustomAddr>, transmit: &Transmit<'_>) -> Poll<io::Result<()>> {
        let Some(friend) = friend(to) else {
            return Poll::Ready(Err(io::Error::other("not a friend behind a TURN server")));
        };
        // Without an address the packet is lost, and QUIC finds another way.
        let Some(allocation) = self.0.now.read().unwrap().clone() else { return Poll::Ready(Ok(())) };
        if self.0.left() == 0 {
            return Poll::Ready(Ok(()));
        }
        if allocation.socket.poll_send_ready(cx)?.is_pending() {
            return Poll::Pending;
        }
        allocation.friends.lock().unwrap().insert(friend, Instant::now());
        for packet in transmit.contents.chunks(transmit.segment_size.unwrap_or(transmit.contents.len()).max(1)) {
            // Refused by the system: lost, as anywhere on the way.
            if allocation.socket.try_send(&allocation.frame(friend, packet)).is_ok() {
                self.0.count(packet.len());
            }
        }
        Poll::Ready(Ok(()))
    }
}

/// Asks for a borrowed address while this friend is stuck on iroh's relay.
pub async fn watch(connection: iroh::endpoint::Connection, turn: Turn) {
    let telling = tokio::spawn(tell(connection.clone(), turn.clone()));
    let mut since = None;
    let mut look = tokio::time::interval(Duration::from_secs(1));
    while connection.close_reason().is_none() {
        tokio::select! {
            _ = look.tick() => {}
            _ = turn.shared.leave.notified() => {
                connection.paths().iter().filter(|path| !path.is_ip() && !path.is_relay()).for_each(|path| path.close());
                since = None;
            }
        }
        if !connection.paths().iter().any(|path| path.is_selected() && path.is_relay()) {
            since = None;
        } else if since.get_or_insert_with(Instant::now).elapsed() >= STUCK {
            turn.want();
        }
    }
    telling.abort();
}

/// Tells a friend which of the host's addresses is borrowed, once they use it,
/// so that Relay does not call it a direct connection. A friend with an older
/// Relay never lets the stream open, and nothing is sent.
async fn tell(connection: iroh::endpoint::Connection, turn: Turn) -> Result<(), iroh::endpoint::WriteError> {
    let (mut stream, mut told) = (None, None);
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let borrowed = turn.shared.now.read().unwrap().as_ref().map(|now| now.relayed);
        let Some(address) = borrowed.filter(|address| told != Some(*address)) else { continue };
        if !connection.paths().iter().any(|path| !path.is_ip() && !path.is_relay()) {
            continue;
        }
        let stream = match &mut stream {
            Some(stream) => stream,
            None => stream.insert(connection.open_uni().await?),
        };
        stream.write_all(&crate::path::Borrowed::encode(address)).await?;
        told = Some(address);
    }
}
