#!/usr/bin/env bash
# scripts/compare-live.sh <screens> [<web folder>]: screens without a saved picture (people/, react/, crew/ of compare/screens-people.js, manage/ of
# screens-manage.js, forward/ of screens-forward.js, poll/), or any of screens.js beside a newer present window than the saved one: first in the present window ($RW_HOME/web), then in the Rust one, each on a fresh server, then compared.
# SIDES=rust draws only that one again. RIG_PORT (53100) as in compare.sh. `crew/` needs a relay-web with PR 97 (2.1.2 or newer) in $RIG_BIN.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}" RIG_PORT="${RIG_PORT:-53100}"
export RIG_DIR="${RIG_DIR:-$PWD/compare/rig/run-$RIG_PORT}"
only="$1"; case "${only%%/*}" in people | react | crew) screens=-people ;; manage | forward) screens=-${only%%/*} ;; *) screens= ;; esac; ours="$(cd "${2:-dist/window}" && pwd)"; out="$PWD/compare/out/live"
[ "$screens" != -forward ] || export RIG_VAULT=1
for side in ${SIDES:-present rust}; do
	web="$ours"; [ $side = rust ] || web="$RW_HOME/web"
	rm -rf "${out:?}/$side/${only%%/*}"; mkdir -p "$out/$side"; export REQ_LOG="$out/$side/requests$screens.txt"; : > "$REQ_LOG"; echo "== $side"
	case "$only" in
	crew/*)
		python3 compare/rig/qa.py "$web" > "$out/$side/rig.log" 2>&1 & rig=$!
		for _ in $(seq 60); do curl -sf -o /dev/null http://127.0.0.1:53202/ && curl -s -o /dev/null http://127.0.0.1:53211/ && break; sleep 0.5; done
		node compare/run.js --screens compare/screens-people.js --nologin 1 --base http://127.0.0.1:53202 --only "crew/sign-in,$only" --out "$out/$side" || true
		kill $rig; wait $rig || true ;;
	*)
		case "$screens" in -people) first=people/accepted, ;; -manage | -forward) first=${screens#-}/accepted, ;; *) first= ;; esac
		compare/rig/up.sh "$web" | tail -n 1; sleep 3
		node compare/run.js --screens "compare/screens$screens.js" --base "http://127.0.0.1:$((RIG_PORT + 1))" --mira "http://127.0.0.1:$((RIG_PORT + 2))" --only "$first$only" --out "$out/$side" || true
		compare/rig/stop.sh ;;
	esac
done
node compare/compare.js "$out/present" "$out/rust" "$only" --show --pictures
if [ "$screens" = -manage ] || [ "$screens" = -forward ]; then diff "$out/present/requests$screens.txt" "$out/rust/requests$screens.txt" && echo "requests: the same"; fi
