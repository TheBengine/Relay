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

The helper connects outbound to Iroh and can use a relay when a direct
connection is unavailable. The extra API listener is on loopback only.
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

