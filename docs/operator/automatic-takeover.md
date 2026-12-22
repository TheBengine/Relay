# Automatic takeover

Rehearse this experimental mode with three independent machines and an isolated community before using it for real users. Verify an [offline backup](backups.md) before upgrading. The DM pin migration advances the database to schema 36.

## Prepare the hosts

1. Install matching client and server builds. Confirm members can sign in using a Relay account or a tested recovery method. Sessions and local password credentials do not migrate.
2. Give each co-host a public HTTPS community origin for its server after election. Configure normal routing, WebSocket forwarding and account provider settings. Use separate private HTTPS origins for votes.
3. Add these flags to the original community server's normal startup command. Connect clients while it is online to learn the standby addresses.

~~~sh
--takeover-protection --standby-url https://community-a.example --standby-url https://community-b.example
~~~

4. Offer the data-copy role to two trusted members. Both must accept on their respective machines over HTTPS.
5. Create or locate each private standby directory under the Relay configuration folder in `takeover-copies/<server-id>`. Keep access private to the service account. It contains community data, signing keys and feed credentials. Never clone one machine's identity onto the other.

## Configure private voting

Create `watch.json` in each enrolled directory. Replace the placeholders with two independent, randomly generated 32-byte secrets encoded as 64 lowercase hexadecimal characters each. Use the original host's exact HTTPS origin for `source`.

~~~json
{
  "source": "https://host.example",
  "community": "https://community-a.example",
  "listen": "127.0.0.1:4891",
  "access": "<secret A>",
  "peer": "https://vote-b.example",
  "peer_access": "<secret B>"
}
~~~

On B, set `community` to `https://community-b.example`, swap the secrets and set `peer` to `https://vote-a.example`. Proxy only `POST /internal/takeover/vote` from each private HTTPS origin to its local listener. Restrict access to the other co-host, preserve authorization headers and keep credentials out of logs. Verify DNS, certificates and firewall rules in both directions.

## Start from the Windows app

Use this option when each standby can dedicate ports 4580 (HTTP) and 4581 (voice) to its promoted host. The HTTPS proxy must forward the corresponding public community address to that host. Keep each private voting address on its separate listener.

1. With the original online, both approved members select **Start automatic takeover** under Hosts and confirm. Relay checks the local configuration, enrolls each machine and waits for both signatures. The app allows 30 minutes for setup including downloads.
2. Schedule a write pause. Once both signatures appear, the administrator selects **Turn on takeover protection**. Both computers automatically install the shared snapshot within the 15-minute arming window and start separate background monitors. No second button press is required on the co-hosts.
3. The monitors can outlive the app. A started process alone does not confirm protection. Check live replication on the original. After a PC restart start the monitor again while the original is reachable, or use a supervised service. The app uses `promoted-host` inside the enrolled directory for the elected server. Preserve this directory across restarts.

## Alternative for supervised services

Use this path instead of starting the app monitor when the host needs custom ports or OS startup. On both PCs select **Prepare standby copy**. Repeat on the first once the second joins. Verify both agreements.

1. Schedule a write pause. As administrator select **Turn on takeover protection**. Both members must repeat **Prepare standby copy** within 15 minutes. A timeout ends the pause without enabling protection.
2. Once each live copy is installed, run the following as a supervised service on that machine. Substitute the enrolled directory and a separate, initially empty data directory. Supply the usual options for its public server route.

~~~sh
relay-server --data /srv/relay/promoted --takeover-from /srv/relay/enrolled --watch-takeover
~~~

## Rehearsal

1. For supervised services wait for both logs to show **Standby is following live changes and serving private votes.** A newly started watcher must first reach the live host. Once protected, the original host pauses writes whenever neither co-host confirms changes.
2. Send a test message and wait for confirmation. Stop the original host. After at least 30 seconds of silence the co-hosts can elect a replacement with two signed votes. Verify exactly one starts serving, the client discovers its address and the message survives sign-in. Check voice rejoin, encrypted DMs, pins and replies. Camera and screen sharing need explicit restart.
3. In a separate rehearsal isolate one standby and stop the original host. The remaining standby must stay passive. Restore connectivity and check recovery. A watcher restarted during an outage cannot vote until it has contacted the source.

Keep the winner's data directory for restarts. Keep the former host offline until you have reconciled its state. Back up the winner and establish a new protected group before relying on another automatic takeover.
