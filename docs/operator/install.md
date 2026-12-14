# Install

## Docker (recommended)

```sh
git clone https://github.com/TheBengine/Relay.git
cd Relay/deploy/linux
cp .env.example .env
```

Edit `.env`:

| Setting | Meaning |
| --- | --- |
| `RELAY_IROH` | Docker starts the Iroh companion by default. Set `0` to disable it. |
| `RELAY_NAME` | Community name shown in the app |
| `RELAY_ADMIN_USER`, `RELAY_ADMIN_PASSWORD` | The owner account, created on the very first start only |
| `RELAY_DOMAIN`, `RELAY_ALLOWED_HOSTS` | Your DNS name, if friends connect by name |
| `RELAY_AUTO_BACKUP_HOURS`, `RELAY_AUTO_BACKUP_KEEP` | Snapshot interval (0 turns it off) and how many to keep |
| `RELAY_GIPHY_API_KEY` | Optional GIF search through the server |
| `RELAY_UPDATE_CHECK` | `1` checks GitHub once a day for a newer release |

Start it:

```sh
docker compose up -d --build                  # plain HTTP on port 4580
docker compose --profile https up -d --build  # HTTPS on 443 with an automatic certificate
docker compose ps                             # STATUS should become "healthy"
```

After the first start, remove `RELAY_ADMIN_PASSWORD` from `.env`. It is not
needed again, and Docker shows container settings to anyone who can run
`docker inspect`.

Friends join with `http://<address>:4580`, or `https://<your domain>` with
the https profile. Use HTTPS for initial login and automatic Iroh discovery.
Direct voice uses **4581/udp**. The Iroh companion forwards voice to that
port locally. See [Iroh deployment and verification](iroh.md).

## Native install with systemd

For a machine without Docker:

```sh
cargo build --locked --release -p relay-server
cargo build --locked --release --manifest-path iroh-helper/Cargo.toml --bin relay-iroh
sudo install -m755 target/release/relay-server iroh-helper/target/release/relay-iroh /usr/local/bin/
sudo useradd --system --home /var/lib/relay --shell /usr/sbin/nologin relay
sudo install -d -o relay -g relay -m700 /var/lib/relay
sudo -u relay RELAY_ADMIN_PASSWORD='choose-a-long-password' \
  relay-server --data /var/lib/relay --init-admin admin
sudo cp deploy/linux/relay-server.service /etc/systemd/system/
sudo systemctl enable --now relay-server
systemctl status relay-server
```

Optional settings such as `RELAY_ALLOWED_HOSTS` or `RELAY_GIPHY_API_KEY` go in
`/etc/relay/relay.env`, one `NAME=value` per line.

## Camera and screen sharing

Voice and chat work with the setup above. Camera and screen sharing also need
the LiveKit media service, configured with the `RELAY_RTC_*` settings. A
ready-made compose service for it is not included yet.
