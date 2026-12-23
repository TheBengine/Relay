#!/usr/bin/env bash
# scripts/compare-live.sh people/|react/|crew/|manage/ [<web folder>]: screens of compare/screens-people.js and screens-manage.js, which have no saved
# reference: first in the present window, then in the Rust one, each on a fresh server, then compared.
# SIDES=rust draws only that one again. RIG_PORT (53100) as in compare.sh. `crew/` needs a relay-web with PR 97 (2.1.2 or newer) in $RIG_BIN.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}" RIG_PORT="${RIG_PORT:-53100}"
export RIG_DIR="${RIG_DIR:-$PWD/compare/rig/run-$RIG_PORT}"
only="$1"; screens=people; [ "${only%%/*}" != manage ] || screens=manage; ours="$(cd "${2:-dist/window}" && pwd)"; out="$PWD/compare/out/live"
for side in ${SIDES:-present rust}; do
	web="$ours"; [ $side = rust ] || web="$RW_HOME/web"
	rm -rf "${out:?}/$side/${only%%/*}"; mkdir -p "$out/$side"; export REQ_LOG="$out/$side/requests-$screens.txt"; : > "$REQ_LOG"; echo "== $side"
	case "$only" in
	crew/*)
		python3 compare/rig/qa.py "$web" > "$out/$side/rig.log" 2>&1 & rig=$!
		for _ in $(seq 60); do curl -sf -o /dev/null http://127.0.0.1:53202/ && curl -s -o /dev/null http://127.0.0.1:53211/ && break; sleep 0.5; done
		node compare/run.js --screens compare/screens-people.js --nologin 1 --base http://127.0.0.1:53202 --only "crew/sign-in,$only" --out "$out/$side" || true
		kill $rig; wait $rig || true ;;
	*)
		first=people/accepted; [ $screens = people ] || first=manage/accepted
		compare/rig/up.sh "$web" | tail -n 1; sleep 3
		node compare/run.js --screens compare/screens-$screens.js --base "http://127.0.0.1:$((RIG_PORT + 1))" --mira "http://127.0.0.1:$((RIG_PORT + 2))" --only "$first,$only" --out "$out/$side" || true
		compare/rig/stop.sh ;;
	esac
done
node compare/compare.js "$out/present" "$out/rust" "$only" --show --pictures
if [ $screens = manage ]; then diff "$out/present/requests-$screens.txt" "$out/rust/requests-$screens.txt" && echo "requests: the same"; fi
