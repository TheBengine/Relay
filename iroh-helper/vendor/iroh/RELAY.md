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
trips) as well, waits for it as long as it can still win (one second at most),
and does not leave such a relay because a later UDP measurement misses it.
tests/near_relay.rs of the helper covers it; run it with --include-ignored.
Remove this patch when upgrading to a version
that provides periodic path selection, and rerun the helper tests.
