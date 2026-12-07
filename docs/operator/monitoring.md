# Health and what to watch

## Is it up?

`docker compose ps` shows `healthy` when the server answers. The check runs
`relay-server --status`, which confirms that the running server is the one that
owns the data folder, not just that something answers on the port. Docker
restarts the server if it stops.

For an outside check (for example with Uptime Kuma or a free uptime service),
watch `http(s)://<address>/api/health`. It returns `"ok":true` and needs no
sign-in.

## The health report

```sh
docker compose exec relay relay-server --data /data --health-report
```

It prints JSON and exits with code 1 when something needs attention. The owner
can also fetch it from `GET /api/admin/health` while signed in.

| Field | Meaning |
| --- | --- |
| `disk.free_bytes`, `disk.total_bytes` | Space on the disk that holds the data folder |
| `auto_backup.last_at`, `auto_backup.overdue` | Time of the newest automatic snapshot, and whether it is more than two intervals old |
| `pre_migration_backups` | How many pre-upgrade snapshots are kept (at most 3) |
| `update` | The latest daily update check, when `RELAY_UPDATE_CHECK=1` |
| `warnings` | Plain sentences for anything that needs you. Empty means all is well |

## What to watch

| Watch for | Why | What to do |
| --- | --- | --- |
| Less than 10% disk free | A full disk stops new messages, uploads and backups | Delete old archives in `~/relay-update-backups/`, lower `RELAY_AUTO_BACKUP_KEEP`, or add space |
| An overdue automatic backup | Something is failing silently | Look for `Automatic backup failed` in `docker compose logs relay` |
| The container restarting again and again | It crashes on start | `docker compose logs relay`; if it started after an update, re-run `relay-update.sh` with the previous tag |
| "Relay x.y.z is available" | Security and stability fixes | Run [`relay-update.sh`](updates.md) |
| No off-machine copy for weeks | One disk failure loses everything | See [Backups](backups.md#keep-a-copy-somewhere-else) |

## Get an alert automatically

A daily cron job that emails or pings you only when there is a warning:

```sh
crontab -e
# 08:00 every day. Replace the curl line with your own notifier.
0 8 * * * cd ~/Relay/deploy/linux && docker compose exec -T relay relay-server --data /data --health-report > /tmp/relay-health.json || curl -fsS -d @/tmp/relay-health.json https://ntfy.sh/<your-private-topic>
```
