#!/bin/sh
# Starts relay-server in a container. On the first start it creates the
# community owner from RELAY_ADMIN_USER / RELAY_ADMIN_PASSWORD, because the
# server refuses to listen on a public interface without one.
set -eu
DATA="${RELAY_DATA:-/data}"

owner_ready() {
    relay-server --data "$DATA" --public-hosting-status 2>/dev/null \
        | grep -q '"owner_initialized":true'
}

# Friends uses the central identity service and must never create a local owner.
people=false
for option in "$@"; do
    if [ "$option" = "--people" ]; then people=true; fi
done
if [ "$people" = true ]; then
    : "${RELAY_ACCOUNT_ISSUER:?Friends requires RELAY_ACCOUNT_ISSUER}"
    : "${RELAY_ACCOUNT_COMMUNITY_URL:?Friends requires RELAY_ACCOUNT_COMMUNITY_URL}"
elif ! owner_ready; then
    if [ -z "${RELAY_ADMIN_USER:-}" ] || [ -z "${RELAY_ADMIN_PASSWORD:-}" ]; then
        echo "First start: set RELAY_ADMIN_USER and RELAY_ADMIN_PASSWORD to create the community owner." >&2
        exit 64
    fi
    relay-server --data "$DATA" --name "${RELAY_NAME:-Relay House}" --init-admin "$RELAY_ADMIN_USER"
fi
# Do not leave the owner password in the server's environment.
unset RELAY_ADMIN_PASSWORD

set -- --data "$DATA" --bind 0.0.0.0 \
    --name "${RELAY_NAME:-Relay House}" \
    --auto-backup-hours "${RELAY_AUTO_BACKUP_HOURS:-24}" \
    --auto-backup-keep "${RELAY_AUTO_BACKUP_KEEP:-14}" \
    "$@"
if [ -n "${RELAY_TRUSTED_PROXY:-}" ]; then
    set -- "$@" --trusted-proxy "$RELAY_TRUSTED_PROXY"
fi
# Keep maintenance commands offline. The companion uses outbound Iroh,
# with a private loopback listener that is never published by Docker.
case "${RELAY_IROH:-1}" in
    1) case " $* " in
        *" --iroh-host "*|*" --migrate-only "*|*" --status "*|*" --help "*) ;;
        *) set -- "$@" --iroh-host ;;
    esac ;;
    0) ;;
    *) echo "RELAY_IROH must be 0 or 1" >&2; exit 64 ;;
esac
exec relay-server "$@"
