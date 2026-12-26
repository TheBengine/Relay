# Local Iroh patch

Based on crates.io iroh 1.3.0, SHA-256 885787b892b5e2507c701f132ecbd45d2bad4bbb75157a19427087c16dadb833.
Source from the Iroh authors, https://github.com/n0-computer/iroh.
Distributed under Apache-2.0 with the upstream BSD notice. Only the library
and build inputs are included. Example and integration target declarations
are omitted from the normalized manifest.

Relay changes in src/socket/remote_map/remote_state.rs re-evaluate the selected
path every three seconds on multipath connections. Timer events leave the
connection alone if the choice stays the same. The same file retains four
per-path counter snapshots and exposes the oldest as a loss baseline. Upstream 1.3.0 only calls
the selector on connection/path events. Keep the upstream upgrade and
hole-punch timer separate. The relay-test-transport dev feature exposes the upstream in-memory transport
from src/lib.rs to run offline multipath tests without a public relay.
Connection::set_send_window in src/endpoint/connection.rs passes on the noq
function of the same name, which upstream 1.3.0 does not offer.
The home relay is chosen in src/net_report.rs, net_report/report.rs and
net_report/probes.rs. Upstream 1.3.0 measures over UDP and stops once three
relays have answered, so a near relay which does not answer there loses to one
on another continent. Relay counts a third of the HTTPS answer (three round
trips) for a relay without a UDP answer, waits for it as long as it can still win
(one second at most), and does not leave such a relay because a later UDP
measurement misses it. HTTPS answers count for 21 minutes instead of five, so
one slow answer does not move the home far away; two full reports without any
answer do.
tests/near_relay.rs of the helper covers it; run it with --include-ignored.
src/socket/first_packets.rs is an experiment, off unless RELAY_IROH_FIRST_PACKETS
is set. The side which opened the connection knocks first when the two homes
look for a direct path. If the other home's router takes that packet in itself,
the answer leaves from another outside port and the two never meet. "short:2"
sends the first packets so that they end after two routers: they open the own
router and never reach the other one. "wait" keeps them back for three seconds.
It needs vendor/netwatch, and is called from remote_state.rs (a new round) and
transports/ip.rs (sending and receiving).
src/outside.rs tells the helper which outside addresses iroh sends to (called
from transports/ip.rs). A TURN server only lets in addresses it has been told
about, and src/turn.rs of the helper passes these on. Path::close in
remote_state/path_watcher.rs closes one path, before a borrowed address is given
back.
Remove this patch when upgrading to a version
that provides periodic path selection, and rerun the helper tests.
