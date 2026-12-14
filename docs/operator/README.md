# Running a Relay server

This guide is for anyone who wants their Relay community to stay online when
their own PC is off. You don't need to be a server expert. If you can copy
commands into a terminal, you can do this.

| Page | What it covers |
| --- | --- |
| [Where to host](where-to-host.md) | Raspberry Pi or mini PC, a NAS (Synology, Unraid), or a cheap VPS |
| [Install](install.md) | Docker (recommended), HTTPS, or a native systemd service |
| [Automatic takeover](automatic-takeover.md) | Experimental setup with two co-hosts and private voting |
| [Backups and restore](backups.md) | Automatic snapshots, copies off the machine, restoring |
| [Updates](updates.md) | One command that backs up, updates and rolls back if needed |
| [Health and what to watch](monitoring.md) | The health report, warnings, and how to get alerted |

## Quick start

On a Linux machine with Docker:

```sh
git clone https://github.com/TheBengine/Relay.git
cd Relay/deploy/linux
cp .env.example .env
nano .env                       # community name, owner account
docker compose up -d --build
docker compose ps               # wait until it says "healthy"
```

Open ports **4580/tcp** and **4581/udp** to the machine, then join from the
Relay app with `http://<machine address>:4580`.

## What you get

- One always-on `relay-server`, restarted automatically if it stops.
- A health check, so Docker knows when the server is really answering.
- A verified database snapshot every 24 hours, keeping the last 14.
- A database snapshot before every schema upgrade, keeping the last 3.
- An update script that restores everything if a new version fails to start.

## What you still own

You keep the machine powered, on the internet, and up to date with security
fixes. Keep at least one copy of your backups somewhere other than that machine.
