# Updates

```sh
cd Relay/deploy/linux
./relay-update.sh             # newest commit on the current branch
./relay-update.sh v0.11.0     # a specific release tag
```

What it does, in order:

1. Fetches the new source and builds the new image while the old server keeps
   running.
2. Stops the server and archives the whole data folder to
   `~/relay-update-backups/relay-data-<time>.tar.gz`.
3. Starts the new version. If the database needs upgrading, the server saves a
   pre-migration snapshot first.
4. Waits up to two minutes for the health check to pass.
5. If it doesn't pass: shows the last log lines, restores the archive, switches
   back to the previous image and source, and starts that again.

Friends are disconnected from step 2 until the server is back, usually a
minute or two.

The archives in `~/relay-update-backups/` are not removed automatically.
Delete old ones when you are happy with an update.

## Knowing when an update exists

Set `RELAY_UPDATE_CHECK=1` in `.env`. Once a day the server asks GitHub for the
newest Relay release, and the [health report](monitoring.md) shows
"Relay x.y.z is available" when there is one. Nothing else about your server is
sent.

## Native (systemd) installs

Build the new version, then:

```sh
sudo systemctl stop relay-server
sudo tar -czf ~/relay-data-$(date +%F).tar.gz -C /var/lib/relay .
sudo install -m755 target/release/relay-server /usr/local/bin/
sudo systemctl start relay-server
sudo -u relay relay-server --data /var/lib/relay --status
```
