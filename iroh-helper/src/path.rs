//! How a connection currently reaches the other side, for the status line.
//!
//! Only the kind of path and its round trip are reported; the other side's
//! address and the relay's name stay inside the helper.
use iroh::{endpoint::Connection, TransportAddr};
use serde::Serialize;
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PathInfo {
    /// `direct`, `turn` (a TURN server passes it on), `relay` or `unknown`.
    pub kind: &'static str,
    pub rtt_ms: f64,
}

pub fn unknown() -> PathInfo {
    PathInfo {
        kind: "unknown",
        rtt_ms: 0.0,
    }
}

pub fn classify(kind: &'static str, rtt: Option<std::time::Duration>) -> PathInfo {
    let rtt_ms = rtt
        .map(|d| d.as_secs_f64() * 1000.0)
        .filter(|ms| ms.is_finite() && *ms >= 0.0 && *ms <= 60_000.0)
        .unwrap_or(0.0);
    PathInfo { kind, rtt_ms }
}

/// The path iroh currently sends on, if it has chosen one. To a friend a
/// borrowed address looks like the host's own, so they name it: `Borrowed`.
pub fn of(connection: &Connection, borrowed: &Borrowed) -> PathInfo {
    connection
        .paths()
        .iter()
        .find(|path| path.is_selected())
        .map(|path| {
            let kind = match path.remote_addr() {
                TransportAddr::Relay(_) => "relay",
                TransportAddr::Ip(address) if !borrowed.is(*address) => "direct",
                // The host's own way to its TURN server is neither.
                _ => "turn",
            };
            classify(kind, Some(path.rtt()))
        })
        .unwrap_or_else(unknown)
}

/// The address the host has borrowed from a TURN server, as the host tells it:
/// four bytes of address and two of port, one after the other on one stream.
/// It only changes what is shown.
#[derive(Clone, Debug, Default)]
pub struct Borrowed(Arc<Mutex<Option<SocketAddrV4>>>);

impl Borrowed {
    pub fn is(&self, address: SocketAddr) -> bool {
        let IpAddr::V4(ip) = address.ip().to_canonical() else { return false };
        *self.0.lock().unwrap() == Some(SocketAddrV4::new(ip, address.port()))
    }

    pub fn encode(address: SocketAddrV4) -> [u8; 6] {
        let ([a, b, c, d], [high, low]) = (address.ip().octets(), address.port().to_be_bytes());
        [a, b, c, d, high, low]
    }

    /// The friend's side, for as long as the connection lasts.
    pub async fn listen(self, connection: Connection) {
        connection.set_max_concurrent_uni_streams(1u32.into());
        while let Ok(mut stream) = connection.accept_uni().await {
            let mut address = [0u8; 6];
            while stream.read_exact(&mut address).await.is_ok() {
                let [a, b, c, d, high, low] = address;
                let address = SocketAddrV4::new(Ipv4Addr::new(a, b, c, d), u16::from_be_bytes([high, low]));
                *self.0.lock().unwrap() = Some(address);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn kinds_and_delays_are_reported_without_addresses() {
        assert_eq!(
            classify("direct", Some(Duration::from_millis(12))),
            PathInfo {
                kind: "direct",
                rtt_ms: 12.0
            }
        );
        let relay = classify("relay", Some(Duration::from_micros(48_500)));
        assert_eq!(relay.kind, "relay");
        assert!((relay.rtt_ms - 48.5).abs() < 0.01);
        assert_eq!(
            classify("direct", Some(Duration::from_secs(10_000))).rtt_ms,
            0.0,
            "an implausible delay is dropped"
        );
        let json = serde_json::to_string(&classify("direct", None)).unwrap();
        assert_eq!(json, r#"{"kind":"direct","rtt_ms":0.0}"#);
    }
    #[test]
    fn only_the_borrowed_address_is_the_stations() {
        let borrowed = Borrowed::default();
        let address = SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000);
        assert!(!borrowed.is(address.into()));
        assert_eq!(Borrowed::encode(address), [203, 0, 113, 7, 0xc3, 0x50]);
        *borrowed.0.lock().unwrap() = Some(address);
        assert!(borrowed.is(address.into()));
        assert!(borrowed.is("[::ffff:203.0.113.7]:50000".parse().unwrap()));
        assert!(!borrowed.is("203.0.113.7:50001".parse().unwrap()));
        assert!(!borrowed.is("[2001:db8::7]:50000".parse().unwrap()));
    }
}
