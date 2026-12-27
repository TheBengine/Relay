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
| `RELAY_TURN_SERVER`, `RELAY_TURN_SECRET` | Optional TURN station of your own, see [When no direct connection is possible](#when-no-direct-connection-is-possible) |
| `RELAY_TURN_KEY_ID`, `RELAY_TURN_KEY_TOKEN` | A key for Cloudflare's TURN service, alone or beside your own station |
| `RELAY_TURN_PEOPLE` | Usernames that may use it when they host from their own PC, separated by commas. Nobody by default. `*`, only with your own station: everybody who signs in, but no guests |
| `RELAY_TURN_MONTHLY_GB` | Relay hands out no more than this many GB in 31 days (own station: 4000, 8000 at most; Cloudflare: 900, 950 at most) |
| `RELAY_TURN_KEY_PEOPLE`, `RELAY_TURN_KEY_MONTHLY_GB` | The same two settings for Cloudflare when you have both. Without names nobody gets Cloudflare |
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

## When no direct connection is possible

Some providers let nothing through between their own customers. Friends then
stay on iroh's free relay, which carries about 0.5 Mbit/s: enough for voice, too
little for a smooth screen share. A TURN server lends the host an outside address
that both homes can reach. Relay asks for one only after a friend has been
without a direct path for a few seconds, and gives it back when nobody uses it.
Voice, pictures and messages stay encrypted end to end; the operator of the TURN
server sees addresses, times and amounts.

### A station of your own

Any small Ubuntu 24.04 machine with a public IPv4 address will do. Copy
[`station.py`](../../deploy/turn-station/station.py) to it and run
`sudo python3 station.py setup`, or give the file as the cloud-init script when
the machine is created. It installs coturn, closes every port but SSH and TURN,
turns on automatic security updates and counts what the machine sends. After 5,000
GB in 31 days (`--monthly-gb`) its firewall drops TURN traffic, whatever anybody's
Relay does, and calls go back to iroh's relay within a few seconds. The same
happens when the station is switched off. One person gets a tenth of what Relay hands
out for your station in 31 days (400 of 4,000 GB), so that nobody uses it up for all.

In the provider's own firewall, let in UDP 3478 and UDP 49152-50175. Then set
`RELAY_TURN_SERVER` to `address:3478` and `RELAY_TURN_SECRET` to what
`/var/lib/relay-station/secret` holds. `sudo relay-station status` says how much was
sent.

[Step by step for Oracle's free machine](oracle-station.md).

### Cloudflare

Relay can use Cloudflare Realtime TURN instead, or as well. Its first 1,000 GB a month are free, and
what comes after is billed. Relay stops before that: a host gets 1 GB at a time,
the server counts it before handing it out, and the host's helper stops when it is
used. At `RELAY_TURN_MONTHLY_GB` in the last 31 days, for everybody together,
nothing more is handed out, and friends go back to iroh's relay by themselves.
Both directions count, though Cloudflare bills only what it sends to the host.
Share the amount out if several servers use one key. Someone who changes their own
copy of Relay can ignore the 1 GB until the sign-in ends after 24 hours, and
Cloudflare has no spending limit. So name only people you trust in
`RELAY_TURN_PEOPLE`, and have no payment method on the account if a bill must be
impossible.

### Both

With a station of your own and a Cloudflare key, the hosting PC measures both when a
friend is stuck: twelve small questions to each, within a second. It takes the one with
the least delay, where lost and uneven answers count against it, and your own
when they are alike. The measurement covers the host's way to the station, not the
friend's. The choice stands for as long as the station is in use. When Cloudflare's
amount is spent, or one of them fails, the other takes over. Each has its own count.
`RELAY_TURN_PEOPLE` and `RELAY_TURN_MONTHLY_GB` are then about your own station; name
who may use Cloudflare in `RELAY_TURN_KEY_PEOPLE`. Hosts with Relay 2.2.0 do not measure
and get your own station.

### For either

Without these settings nothing changes. A server that signs people in also hands short-lived
access, never the key or secret itself, to the people named there who host from their own PC.

To try TURN on one hosting PC without a service, write a sign-in to a file with
`sudo relay-station sign-in` on your station (it goes to `/var/lib/relay-station/turn.json`), or with
`python scripts/turn-signin.py turn-key.txt turn.json` for Cloudflare, and start Relay with
`RELAY_TURN_FILE` set to its full path. A sign-in from another TURN provider works
in the same file. It carries `most_bytes` and then stops.
Relay removes the file when it takes it, so each one counts once.

## Camera and screen sharing

Voice and chat work with the setup above. Camera and screen sharing also need
the LiveKit media service, configured with the `RELAY_RTC_*` settings. A
ready-made compose service for it is not included yet.
