#!/usr/bin/env bash
# Update an always-on Relay host that runs with docker compose, with a full
# backup first and an automatic rollback if the new server is not healthy.
#
#   ./relay-update.sh            # update to the newest commit on the current branch
#   ./relay-update.sh v0.11.0    # update to a tag or commit
#
# Run it from deploy/linux in a git checkout of Relay. Friends are disconnected
# for the duration of the update (normally a few minutes while it builds).
set -euo pipefail
cd "$(dirname "$0")"
TARGET="${1:-}"
BACKUPS="${RELAY_UPDATE_BACKUPS:-$HOME/relay-update-backups}"
COMPOSE=(docker compose)
PROJECT="$("${COMPOSE[@]}" config --format json | sed -n 's/^ *"name": *"\([^"]*\)".*/\1/p' | head -n1)"
VOLUME="${PROJECT}_relay-data"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

log() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$*"; }

wait_healthy() {
    local id status
    id="$("${COMPOSE[@]}" ps -q relay)"
    for _ in $(seq 1 60); do
        status="$(docker inspect -f '{{.State.Health.Status}}' "$id" 2>/dev/null || echo missing)"
        [ "$status" = healthy ] && return 0
        [ "$status" = unhealthy ] && return 1
        sleep 2
    done
    return 1
}

git_before="$(git rev-parse HEAD)"
log "Fetching source"
git fetch --tags --quiet origin
if [ -n "$TARGET" ]; then
    git -c advice.detachedHead=false checkout --quiet "$TARGET"
else
    git pull --ff-only --quiet
fi
git_after="$(git rev-parse HEAD)"
if [ "$git_before" = "$git_after" ] && docker image inspect relay-server:local >/dev/null 2>&1; then
    log "Already up to date ($(git rev-parse --short HEAD))"
    exit 0
fi

log "Building $(git rev-parse --short HEAD) while the old server keeps running"
if docker image inspect relay-server:local >/dev/null 2>&1; then
    docker tag relay-server:local relay-server:previous
fi
"${COMPOSE[@]}" build relay

log "Stopping the server and backing up the whole data volume"
mkdir -p "$BACKUPS"
"${COMPOSE[@]}" stop relay
ARCHIVE="$BACKUPS/relay-data-$STAMP.tar.gz"
docker run --rm -v "$VOLUME":/data:ro -v "$BACKUPS":/backup debian:bookworm-slim \
    tar -czf "/backup/$(basename "$ARCHIVE")" -C /data .
log "Backup saved: $ARCHIVE"

log "Starting the new server"
"${COMPOSE[@]}" up -d relay
if wait_healthy; then
    log "Update finished: $(git rev-parse --short "$git_before") -> $(git rev-parse --short HEAD)"
    exit 0
fi

log "New server is not healthy; rolling back"
"${COMPOSE[@]}" logs --tail 50 relay || true
"${COMPOSE[@]}" stop relay
docker run --rm -v "$VOLUME":/data -v "$BACKUPS":/backup debian:bookworm-slim \
    sh -c 'find /data -mindepth 1 -delete && tar -xzf "/backup/$1" -C /data' sh "$(basename "$ARCHIVE")"
if docker image inspect relay-server:previous >/dev/null 2>&1; then
    docker tag relay-server:previous relay-server:local
fi
git -c advice.detachedHead=false checkout --quiet "$git_before"
"${COMPOSE[@]}" up -d --no-build relay
if wait_healthy; then
    log "Rolled back to $(git rev-parse --short HEAD); data restored from $ARCHIVE"
else
    log "Rollback started but the server is still not healthy. Check: docker compose logs relay"
fi
exit 1
