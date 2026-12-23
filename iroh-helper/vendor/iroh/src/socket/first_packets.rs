//! Relay's addition: the first packets of a hole punch to the other home.
//!
//! The side which opened the connection sends its first packet before the other side knows
//! about the attempt. A home router which takes that packet in itself, rather than ignoring
//! it, then has an entry for exactly the pair of addresses the answer needs, gives the
//! answer another outside port, and the two sides miss each other from then on.
//!
//! `RELAY_IROH_FIRST_PACKETS` chooses what happens to packets for an outside address nothing
//! has come from yet:
//! - unset: they are sent as usual.
//! - `wait`: they are kept back for [`EARLY`], so the other side sends first.
//! - `short` or `short:<routers>`: for [`EARLY`] they are sent, but only get that many routers
//!   far. They open the own router and end before the other home.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use n0_future::time::Instant;
use tracing::debug;

/// How long the other side gets for its first packet. The request goes through the relay.
const EARLY: Duration = Duration::from_secs(3);
/// Own router and the provider's first one. The next one ends the packet.
const SHORT: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Usual,
    Wait,
    Short(u32),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Send {
    Usual,
    Not,
    Short(u32),
}

fn mode(value: Option<&str>) -> Mode {
    match value {
        Some("wait") => Mode::Wait,
        Some("short") => Mode::Short(SHORT),
        Some(value) => match value.strip_prefix("short:").map(str::parse) {
            Some(Ok(ttl @ 1..=64)) => Mode::Short(ttl),
            _ => Mode::Usual,
        },
        None => Mode::Usual,
    }
}

static MODE: LazyLock<Mode> =
    LazyLock::new(|| mode(std::env::var("RELAY_IROH_FIRST_PACKETS").ok().as_deref()));
static ANY: AtomicBool = AtomicBool::new(false);
static UNHEARD: LazyLock<Mutex<HashMap<SocketAddr, Instant>>> = LazyLock::new(Default::default);

/// Whether the address is on the internet, so that routers of two homes are in between.
fn outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified())
        }
        IpAddr::V6(ip) => ip.segments()[0] & 0xe000 == 0x2000,
    }
}

/// A round of hole punching to these addresses starts now.
pub(super) fn round(addresses: impl Iterator<Item = SocketAddr>) {
    if *MODE == Mode::Usual {
        return;
    }
    let now = Instant::now();
    let mut unheard = UNHEARD.lock().expect("poisoned");
    unheard.retain(|_, start| now.duration_since(*start) < EARLY);
    for address in addresses.filter(|address| outside(address.ip())) {
        debug!(%address, mode = ?*MODE, "first packets of a hole punch");
        unheard.insert(address, now);
    }
    ANY.store(!unheard.is_empty(), Ordering::Release);
}

/// A packet came from this address, so the way is open.
pub(super) fn heard(address: SocketAddr) {
    if !ANY.load(Ordering::Acquire) {
        return;
    }
    let mut unheard = UNHEARD.lock().expect("poisoned");
    if unheard.remove(&address).is_some() {
        debug!(%address, "the other side came through");
        ANY.store(!unheard.is_empty(), Ordering::Release);
    }
}

/// How a packet to this address goes out now.
pub(super) fn send(address: SocketAddr) -> Send {
    if !ANY.load(Ordering::Acquire) {
        return Send::Usual;
    }
    let mut unheard = UNHEARD.lock().expect("poisoned");
    match unheard.get(&address) {
        Some(start) if start.elapsed() < EARLY => match *MODE {
            Mode::Usual => Send::Usual,
            Mode::Wait => Send::Not,
            Mode::Short(ttl) => Send::Short(ttl),
        },
        Some(_) => {
            unheard.remove(&address);
            ANY.store(!unheard.is_empty(), Ordering::Release);
            Send::Usual
        }
        None => Send::Usual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_read_and_nonsense_changes_nothing() {
        assert_eq!(mode(None), Mode::Usual);
        assert_eq!(mode(Some("wait")), Mode::Wait);
        assert_eq!(mode(Some("short")), Mode::Short(SHORT));
        assert_eq!(mode(Some("short:2")), Mode::Short(2));
        for value in ["", "short:0", "short:200", "short:x", "other"] {
            assert_eq!(mode(Some(value)), Mode::Usual, "{value}");
        }
    }

    #[test]
    fn only_internet_addresses_have_two_home_routers_in_between() {
        for ip in ["44.55.66.2", "2a01:4f8::1"] {
            assert!(outside(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["192.168.1.2", "10.0.0.1", "127.0.0.1", "169.254.1.1", "fe80::1", "fd00::1"] {
            assert!(!outside(ip.parse().unwrap()), "{ip}");
        }
    }
}
