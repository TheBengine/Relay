#!/usr/bin/env bash
# scripts/compare-account.sh <screens> [<web folder>]: like compare.sh, for screens-account.js: signed out,
# or signed in at a Friends service, which has the groups: scripts/compare-account.sh group/
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}"
only="$1"; web="$(cd "${2:-dist/window}" && pwd)"; out="$PWD/compare/out/account"; rm -rf "$out"; mkdir -p "$out"
first=""; case "$only" in account/*) ;; *) first="account/relay-account-sign-in,account/signed-in," ;; esac
python3 compare/rig/qa.py "$web" > "$out/rig.log" 2>&1 & rig=$!
trap 'kill $rig' EXIT
for _ in $(seq 60); do curl -sf -o /dev/null http://127.0.0.1:53202/ && curl -s -o /dev/null http://127.0.0.1:53211/ && break; sleep 0.5; done
node compare/run.js --screens compare/screens-account.js --nologin 1 --base http://127.0.0.1:53202 --only "$first$only" --out "$out" || true
IFS=, read -ra parts <<< "$only"
for part in "${parts[@]}"; do node compare/compare.js "$RW_HOME/reference" "$out" "$part" --show --pictures; done
