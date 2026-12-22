# Iroh for a Linux community or Friends service

Keep the existing HTTPS address, account provider, recovery settings, database
and media service. Friends and communities must have separate data directories
and separate Iroh identities. Do not mount a Friends volume in the community
Compose project.

## Startup

Docker builds both binaries. The entrypoint enables Iroh by default.
Set `RELAY_IROH=0` to opt out. For a native installation put `relay-iroh`
beside `relay-server` and add `--iroh-host` to the normal service command.
The example systemd unit includes it. Keep `--people` on a dedicated Friends
service. Initialize a community owner locally before opening the service.

The helper connects outbound to Iroh. It compares available paths to the
same endpoint using QUIC round-trip time and packet loss. It favors direct
paths by 15 ms, so a relay can take over when a direct path is unavailable
or performs substantially worse. The loss penalty starts after 64 datagrams
and two losses. Each percentage point of recent path loss adds 10 ms to
the score, up to 100 ms. The helper reassesses open alternatives every three seconds, using up to
12 seconds of counter history once available. A working path stays selected until another path
improves the score by 10% (at least 5 ms, at most 25 ms). Reported latency
excludes these scoring adjustments.

The helper uses the nearest public relay as its home. It measures them over UDP
and, for a relay that does not answer there, over HTTPS. One slow HTTPS answer
does not move it to another relay.

The helper asks the router for a UDP port (UPnP, PCP or NAT-PMP), so a direct
path also works behind routers where both ends knocking at once fails. Only
its own encrypted Iroh port is opened; a router with this turned off is left
alone, and the relay stays available.

Public relays limit how much one connection may send. The sender holds back
as soon as the round trip grows. When pictures wait for longer than 0.15 seconds,
the helper tells the server, and whoever shares sends less. Only when more than
1.5 seconds of picture waits (0.7 where nobody can be told) are whole old
pictures left out. A shared screen gets worse there, but voice stays on time.

Each peer chooses its own outbound path. Update the helper on the client
and host to apply the policy in both directions. The extra API listener is on loopback only.
No new inbound Docker port is needed. A helper startup failure stops the
service. Configure the service manager to restart it on failure.

Keep the private `iroh-host` directory under the data root, mode 0700,
with its existing owner. Back up the entire stopped data directory, including
this directory, before an upgrade. Never share its files or run two copies
of the identity at once. A database-only restore does not restore this identity.

## How clients connect

Existing Iroh invitations still work. For a canonical HTTPS address, the
client signs in or restores the saved session and checks the service identity.
A compatible server advertises `iroh-host-v1` in the authenticated bootstrap.
The client obtains the route from the authenticated `GET /api/transport/iroh`
on that same service. For Friends this is normally under `/people`. Forward
the whole prefix through the existing HTTPS proxy. Do not cache or log the
route response. It contains the private route admission value.

With the default connection preference, the client checks the new route
against the original server ID before moving API requests, events and voice
to Iroh. The canonical URL remains the account and conversation identifier.
The initial HTTPS session remains usable when discovery fails. A failed
active route needs reconnection. Restart the client to repeat discovery
after changing the host identity or disabling Iroh.

The Relay account provider still uses HTTPS. Friends continues to store
private messages for offline recipients. This is a transport change, not a
migration of account data. Video and screen sharing still require the
existing RTC deployment. The standalone host does not enable a media tunnel.

## Staging checks

1. Preserve the running image and configuration. Stage an isolated service
   with its own data and identity. Use the same binary pair for verification.
2. Check `/health` for `ok`, the expected server ID, protocol 2, schema 36,
   the expected `people_service` value and `iroh_host=true`. The last flag
   confirms local startup only. Verify RTC separately.
3. On two different networks, sign in, check the connection display for Iroh,
   exchange a DM, go offline, send another DM and reconnect. Verify history,
   pins, replies, channel chat, a private call and an ordinary server call.
4. Restart the service and client. Verify the same identity and conversation
   history. Test the direct HTTPS path with an older client too.
5. On failure, stop the test service. For transport rollback, disable the
   helper, restart the service and restart the clients. Keep the existing
   database and endpoint files. Follow the separate Friends upgrade guide
   for database rollback.


## Planned community moves (staging)

On a disposable community, set `RELAY_PLANNED_HANDOVER=1` on the source
server and restart it to advertise the final switch in the desktop app.
The switch is hidden by default and always hidden on Friends services.
This flag controls the advertised UI capability. The handover protocol
still requires the existing approvals and signed transfer checks.

Before shutting down the source, open **Move this community** under hosting.
Keep both computers online. Have the receiving member accept, check the
destination, confirm the service pause, and confirm the permanent transfer
only when ready. Expect calls to need a rejoin. Verify that only the new
host writes, that accounts and history are intact, and that restarting
the old host cannot resume writes. Test cancellation before the final
grant separately. Do not enable this on production data until the two-PC
acceptance checks pass.

Closing the client never grants ownership. Losing a local voice gateway
only changes the audio path. Neither event promotes a server replica.
