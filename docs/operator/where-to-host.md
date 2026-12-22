# Where to host

Relay's server is light. A small community (a few dozen people, voice and chat)
runs comfortably on 1 CPU core and 1 GB of RAM. Disk use grows with messages
and attachments; start with at least 10 GB free.

Building the server image needs more than running it: give the build 2 GB of
RAM or more.

## Raspberry Pi or a mini PC at home

Good for: a friend group where someone already has a box that is always on.

- A Raspberry Pi 4 or 5 (4 GB or more) or any small x86 PC. It must run a
  **64-bit** Linux, such as Raspberry Pi OS 64-bit, Debian or Ubuntu.
- Install Docker: `curl -fsSL https://get.docker.com | sh`, then log out and
  back in.
- Follow [Install](install.md). The first build on a Pi is slow; let it run.
- In your router, forward **4580/tcp** and **4581/udp** to the box, and give
  the box a fixed local address (a DHCP reservation).
- Home connections often change their public address. Use a dynamic DNS name
  (many routers offer one), so friends have an address that keeps working.
  Relay moves to [iroh](iroh.md) after sign-in. Tailscale also works, but then
  every friend needs a Tailscale account.
- Run it from an SSD or a good USB drive rather than an SD card. A database on
  a cheap SD card wears it out.

## A NAS (Synology, Unraid, TrueNAS)

Good for: you already have a NAS that is always on.

- **Synology** (DSM 7.2 or later, x86 or ARM64 model): install *Container
  Manager*. Copy the `Relay` folder to the NAS, then in Container Manager create
  a **Project** from `Relay/deploy/linux/docker-compose.yml`, after making
  `.env` from `.env.example`. Allow 4580/tcp and 4581/udp in the Synology
  firewall and your router.
- **Unraid**: install the *Docker Compose Manager* plugin, add a stack that
  points at `Relay/deploy/linux`, and start it. Forward the two ports.
- **TrueNAS SCALE**: use a custom app with the compose file, or a Linux VM
  with Docker.

The data lives in the `relay-data` Docker volume. Include that volume in the
NAS's own backup jobs.

## A cheap VPS

Good for: the best uptime, no router setup, and a fixed public address.

- Any provider with a 1 vCPU, 1–2 GB plan and a Debian or Ubuntu image works.
  Choose a data centre close to most of your friends for lower voice delay.
- Install Docker (`curl -fsSL https://get.docker.com | sh`), then follow
  [Install](install.md) and use the **https** profile with a domain name.
- Open the ports in the provider's firewall and on the server, for example
  `sudo ufw allow 443/tcp; sudo ufw allow 80/tcp; sudo ufw allow 4581/udp`.
- Remember that the provider can access the machine. In protected (end-to-end
  encrypted) communities they still can't read messages or calls, but they can
  see who is connected and when.

## Hosting for someone else

If you run a server for friends on your own machine, it uses your CPU, memory
and bandwidth. Set limits with the server options `--storage-limit` and
`--user-storage-limit` (in bytes; add them under `command:` for the `relay`
service in `docker-compose.yml`), and
see [Health and what to watch](monitoring.md) to notice when it grows.
