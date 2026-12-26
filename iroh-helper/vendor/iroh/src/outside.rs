//! Relay's addition: tells which outside addresses this program sends packets to.
//!
//! While two homes look for a direct path, the side which accepted the connection sends
//! probes to the addresses the other side named, and only noq knows those. A TURN server
//! has to be told whom to let through, so Relay asks for them here.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

static WATCHED: AtomicBool = AtomicBool::new(false);
static SENT_TO: LazyLock<Mutex<HashMap<Ipv4Addr, Instant>>> = LazyLock::new(Default::default);
/// More than one friend's addresses, and never without a bound.
const MOST: usize = 256;

/// Starts or stops remembering the addresses.
pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
    if !on {
        SENT_TO.lock().expect("poisoned").clear();
    }
}

/// The public IPv4 addresses something was sent to within `period`.
pub fn sent_to(period: Duration) -> Vec<Ipv4Addr> {
    let mut sent_to = SENT_TO.lock().expect("poisoned");
    sent_to.retain(|_, last| last.elapsed() < period);
    sent_to.keys().copied().collect()
}

pub(crate) fn sending(address: SocketAddr) {
    if !WATCHED.load(Ordering::Acquire) {
        return;
    }
    let SocketAddr::V4(address) = address else { return };
    let ip = *address.ip();
    if ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return;
    }
    let mut sent_to = SENT_TO.lock().expect("poisoned");
    if sent_to.len() < MOST || sent_to.contains_key(&ip) {
        sent_to.insert(ip, Instant::now());
    }
}
