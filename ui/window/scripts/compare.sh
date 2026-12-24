#!/usr/bin/env bash
# scripts/compare.sh <screens> [--web <folder>] [--keep]: drives a window through
# screens of compare/screens.js on a fresh server and compares each with the
# saved one of the present window, element by element and pixel by pixel.
#
#   scripts/compare.sh friends/                 a whole area (later screens build on earlier ones)
#   scripts/compare.sh friends/online,dm/       several beginnings
#   scripts/compare.sh friends/ --web $RW_HOME/web   the present window against itself
#
# Without --web it builds the Rust window first. RIG_PORT (53100) takes three ports.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}" RIG_PORT="${RIG_PORT:-53100}"
export RIG_DIR="${RIG_DIR:-$PWD/compare/rig/run-$RIG_PORT}"
only="$1"; shift; web=""; keep=""
while [ $# -gt 0 ]; do case "$1" in --web) web="$2"; shift 2 ;; --keep) keep=1; shift ;; *) echo "unknown: $1" >&2; exit 2 ;; esac; done
[ -n "$web" ] || { scripts/window.sh; web="$PWD/dist/window"; }
out="$PWD/compare/out/$RIG_PORT"; rm -rf "$out"; mkdir -p "$out"
[ -n "$keep" ] || trap 'compare/rig/stop.sh' EXIT
compare/rig/up.sh "$(cd "$web" && pwd)" | tail -n 1; sleep 3
node compare/run.js --base "http://127.0.0.1:$((RIG_PORT + 1))" --mira "http://127.0.0.1:$((RIG_PORT + 2))" --only "$only" --out "$out"
IFS=, read -ra parts <<< "$only"
for part in "${parts[@]}"; do node compare/compare.js "$RW_HOME/reference" "$out" "$part" --show --pictures; done
