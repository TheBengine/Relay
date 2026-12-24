#!/usr/bin/env bash
# scripts/between.sh <name> <pc>=present|rust ... [-- --only friends/]: people beside each other (compare/steps-between.js), a client chosen for each.
# Kept in compare/out/between/<name>/<pc>/. Then: node compare/between-diff.js <name> <other name>. $RIG_BIN: relay-server and relay-web of main (compare/rig/README.md).
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}" PEOPLE_PORT="${PEOPLE_PORT:-53300}"
: "${RIG_BIN:?folder with relay-server and relay-web, see compare/rig/README.md}"
name="$1"; shift; out="$PWD/compare/out/between/$name"; pcs=(); names=()
while [ $# -gt 0 ] && [ "$1" != -- ]; do
	case "${1#*=}" in present) web="$RW_HOME/web" ;; rust) web="${RUST_WEB:-$PWD/dist/window}" ;; *) web="${1#*=}" ;; esac
	pcs+=("${1%%=*}=$web"); names+=("${1%%=*}"); shift
done
[ $# -eq 0 ] || shift
rm -rf "${out:?}"; mkdir -p "$out"
python3 compare/rig/people.py "${pcs[@]}" > "$out/rig.log" 2>&1 & rig=$!
trap 'kill $rig 2>/dev/null; wait $rig 2>/dev/null || true' EXIT
for _ in $(seq 100); do curl -s -o /dev/null "http://127.0.0.1:$((PEOPLE_PORT + 20))/people" && curl -sf -o /dev/null "http://127.0.0.1:$((PEOPLE_PORT + ${#pcs[@]}))/" && break; sleep 0.3; done
node compare/between.js --out "$out" --port "$PEOPLE_PORT" --pcs "$(IFS=,; echo "${names[*]}")" "$@"
