# Upgrade the dedicated Friends service to 2.0.7

Read [Iroh deployment](iroh.md) before upgrading. Keep the existing HTTPS address for login and old clients. This source package includes the schema 36 DM changes. Build on a Linux Docker host from the extracted root. Keep the existing Friends deployment settings, service identity, data directory, proxy routes, voice configuration and credentials. Do not start the community Compose stack over the Friends volume.

~~~sh
docker build -f deploy/linux/Dockerfile -t relay-friends:2.0.7-dm36 .
docker run --rm --entrypoint relay-server relay-friends:2.0.7-dm36 --help
~~~

1. Record the current image digest, deployment configuration and Friends server ID from the public health endpoint. Check the service reports `people_service=true`. Identify its dedicated data volume and ensure the new process can read and write a separate staging copy.
2. Pause traffic, stop only Friends, and make a complete offline copy of its data including SQLite side files and uploads. Verify the backup can be restored. Keep the original unchanged. Use another copy for staging.
3. Run the new image against the staged volume with the existing server environment, the existing Relay account issuer, client ID and public community URL ending in `/people`. Use `--people --migrate-only` for the migration and `--people` for normal operation. Keep the staged service isolated until checked. Never run two writers against the same directory.
4. Check the health endpoint for the original server ID, version 2.0.7, schema 36, Friends mode and the previous RTC status. Verify account login metadata, a signed-in test session, previous DMs, pins, replies and a private call before reopening traffic.
5. If any check fails before reopening traffic, stop the new service and restore the old image with the untouched original data and configuration. Do not open the migrated database with the old server. After accepting new messages, reconcile those changes before any rollback.
