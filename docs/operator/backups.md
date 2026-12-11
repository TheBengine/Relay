# Backups and restore

## What is backed up automatically

- **Every 24 hours** (`RELAY_AUTO_BACKUP_HOURS`), the server writes a verified
  copy of the community database to `backups/auto/` in its data folder and
  keeps the newest 14 (`RELAY_AUTO_BACKUP_KEEP`). It runs while people are
  connected; nobody is kicked out.
- **Before every database upgrade**, the server saves `backups/pre-migration-*.sqlite3`
  and keeps the newest 3.
- **Before every update** with `relay-update.sh`, the whole data folder is
  archived to `~/relay-update-backups/`.

Attachments are stored in the database, so every snapshot includes them.

## Keep a copy somewhere else

All of the above live on the same disk as the server. If that disk dies, they
go with it. Now and then, copy the **whole data folder** to another machine
or cloud storage:

```sh
cd Relay/deploy/linux
docker compose stop relay
docker run --rm -v linux_relay-data:/data:ro -v "$PWD":/backup debian:bookworm-slim \
  tar -czf /backup/relay-data-$(date +%F).tar.gz -C /data .
docker compose start relay
```

Copy the whole folder, not just a `.sqlite3` file. Passwords and sign-ins are
sealed with a key in `credential-seal/`. A database restored without that key
works, but every member must reset their password.

If you announce live calls in Discord with a webhook, its URL is in
`discord-live/webhook.url`, so a whole-folder copy contains it too. Anyone
with that URL can post in that Discord channel; keep the copy private, or
delete the webhook in Discord and make a new one if a copy leaks.

## Restore

**A database snapshot on the same server:** sign in as the owner and use the
backups section of the administration panel, or stop the server and run:

```sh
docker compose stop relay
docker compose run --rm --entrypoint relay-server relay \
  --data /data --restore /data/backups/auto/auto-20261207T030000Z.sqlite3
docker compose up -d
```

Restoring signs everyone out. The server keeps a copy of the database it
replaced in `backups/`.

**A whole data folder archive** (a new machine, or after a failed disk):

```sh
docker compose up --no-start relay
docker run --rm -v linux_relay-data:/data -v "$PWD":/backup debian:bookworm-slim \
  sh -c 'find /data -mindepth 1 -delete && tar -xzf /backup/relay-data-2026-12-07.tar.gz -C /data'
docker compose up -d
```

## What backups can't bring back

Members' private device keys never leave their devices. Encrypted history that
only existed on a lost device can't be recovered from a server backup.
