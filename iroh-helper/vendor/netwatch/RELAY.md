# Local netwatch patch

Based on crates.io netwatch 0.19.3 by the n0 authors, https://github.com/n0-computer/net-tools.
Distributed under MIT OR Apache-2.0. The integration test targets are omitted
from the manifest.

Relay adds UdpSocket::try_send_noq_with_ttl in src/udp.rs: it sends one
datagram which ends after the given number of routers. iroh's vendored
src/socket/first_packets.rs uses it. Without that file, remove this copy and
its line in the helper's Cargo.toml.
