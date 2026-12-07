# Always-on Linux host

A Windows PC that hosts the community goes offline when it sleeps, updates or
is switched off. For a group that wants Relay to "just be there", run the
community server on an always-on Linux machine instead: a small VPS, a home
server or a Raspberry Pi–class box with a 64-bit CPU. Clients connect to it
exactly like any other Relay host.

This setup runs one `relay-server` process. It does not use takeover, handover
or LAN gateways, so there is less that can go wrong.

## What you need

- Linux with Docker and the Compose plugin (or systemd for a native install).
- Ports open in the firewall and router: **4580/tcp** (or 443 with HTTPS) and
  **4581/udp** for voice.
- A DNS name pointing at the machine if you want HTTPS (recommended on the
  internet).

## Docker (recommended)

```sh
git clone https://github.com/TheBengine/Relay.git
cd Relay/deploy/linux
cp .env.example .env
nano .env                      # name, owner account, domain
docker compose up -d --build   # plain HTTP on :4580
# or, with an automatic HTTPS certificate on :443:
docker compose --profile https up -d --build
```

The first start creates the community owner from `RELAY_ADMIN_USER` and
`RELAY_ADMIN_PASSWORD`. After that you can delete `RELAY_ADMIN_PASSWORD` from
`.env`; it is only read once, and `docker inspect` shows container settings.

Check it:

```sh
docker compose ps              # STATUS should say "healthy"
docker compose logs -f relay
```

Friends then join with `http://<host>:4580` or `https://<your domain>`.

The health check runs `relay-server --status`, which verifies that the running
server answers and is the same instance that owns the data volume. `docker
stop` sends SIGTERM, which the server treats like Ctrl+C: it finishes the
graceful shutdown instead of being killed.

## Backups

`RELAY_AUTO_BACKUP_HOURS` (default 24) takes a verified SQLite snapshot of the
community database into `backups/auto/` in the data volume, and keeps the newest
`RELAY_AUTO_BACKUP_KEEP` (default 14). Snapshots are taken while the server
runs; nobody is disconnected.

Attachments are stored in the database, so each snapshot includes them. The
snapshots live on the same disk as the server, so also keep a copy elsewhere,
for example by archiving the whole volume now and then:

```sh
docker compose stop relay
docker run --rm -v linux_relay-data:/data:ro -v "$PWD":/backup debian:bookworm-slim \
  tar -czf /backup/relay-data.tar.gz -C /data .
docker compose start relay
```

To restore a database snapshot, use the administration panel in the app, or
stop the server and run `relay-server --data /data --restore <file>`.

Backups do not contain members' private device keys. Encrypted history that
only lives on a lost device cannot be recovered from a server backup.

## Online GIFs

Set `RELAY_GIPHY_API_KEY` in `.env` (a free key from developers.giphy.com) to
let members search GIFs through this server. The key stays on the host,
members do not need their own, and GIPHY sees the server's address instead of
each member's. `/api/health` then reports `"gif_proxy": true`.

## Updating

```sh
cd Relay/deploy/linux
./relay-update.sh           # newest commit on the current branch
./relay-update.sh v0.11.0   # a specific tag
```

The script builds the new image while the old server keeps running, then stops
the server, archives the whole data volume to `~/relay-update-backups/`, and
starts the new version. If the new server is not healthy within two minutes it
restores the archive, switches back to the previous image and source, and
starts that again.

## Native install with systemd

```sh
cargo build --release -p relay-server
sudo install -m755 target/release/relay-server /usr/local/bin/
sudo useradd --system --home /var/lib/relay --shell /usr/sbin/nologin relay
sudo install -d -o relay -g relay -m700 /var/lib/relay
sudo -u relay RELAY_ADMIN_PASSWORD='…' relay-server --data /var/lib/relay --init-admin admin
sudo cp deploy/linux/relay-server.service /etc/systemd/system/
sudo systemctl enable --now relay-server
systemctl status relay-server
```

Optional settings (for example `RELAY_ALLOWED_HOSTS=relay.example.com`) go in
`/etc/relay/relay.env`.

## Not covered yet

- Camera and screen sharing need the LiveKit media service (`RELAY_RTC_*`).
  Voice works without it. A compose service for LiveKit is a follow-up.
- The Friends service (`--people`) runs as a separate server with its own data
  folder and is not part of this compose file.
