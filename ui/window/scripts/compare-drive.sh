#!/usr/bin/env bash
# scripts/compare-drive.sh <what> [<pages>] [<web folder>]: does things by clicks in the present window and in the Rust one,
# each on a fresh server, and shows where what they send or show differs. Two at once when they get ports of their own (AT=20).
#   settings notifications,language    every switch, choice and list, on, off and after a reload (compare/drive-settings.js)
#   buttons relay_help,guild:relay_hosts   every button of these pages (drive-buttons.js)
#   trouble refuse|slow|gone           refused and slow answers, and a server that goes away and comes back (drive-trouble.js)
#   flows                              whole errands: backup, another PC, invite, join, host, remove, report (drive-flows.js)
#   devices                            the encryption page with people, devices, codes, a backup and a transfer (drive-devices.js)
#   owner                              handing the community over, and the second step of signing in (drive-owner.js)
#   signin [last]                      signed out: first start, joining, signing in, wrong answers (drive-signin.js)
set -uo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}"
what="$1"; more="${2:-}"; web="$(cd "${3:-dist/window}" && pwd)"; at="${AT:-0}"
out="$PWD/compare/out/drive"; mkdir -p "$out"; name="$what-${more//[,:]/_}"
one() {
	export RIG_PORT="$2" RIG_DIR="/tmp/rig-drive-$2"; [ "$what" = flows ] && export SEED_PROTECTED=1; [ "$what" = owner ] && export RIG_MIRA="$3"
	compare/rig/up.sh "$3" > "$out/$name-$1.rig" 2>&1; sleep 3
	timeout 560 node "compare/drive-$what.js" "$(($2 + 1))" "$more" > "$out/$name-$1.txt" 2>&1; compare/rig/stop.sh
}
signed_out() { # Its rig has one set of ports, so one window after the other.
	python3 compare/rig/qa.py "$2" > "$out/$name-$1.rig" 2>&1 & local rig=$!
	for _ in $(seq 60); do curl -sf -o /dev/null http://127.0.0.1:53202/ && curl -s -o /dev/null http://127.0.0.1:53211/ && break; sleep 0.5; done
	timeout 300 node compare/drive-signin.js 53202 "$more" > "$out/$name-$1.txt" 2>&1; kill "$rig"; wait "$rig" 2>/dev/null; sleep 1
}
if [ "$what" = signin ]; then signed_out present "$RW_HOME/web"; signed_out rust "$web"
else one present $((53600 + at)) "$RW_HOME/web" & one rust $((53800 + at)) "$web" & wait; fi
grep -Hn STOPPED -A3 "$out/$name-present.txt" "$out/$name-rust.txt"
wc -l "$out/$name-present.txt" "$out/$name-rust.txt" | head -2
diff "$out/$name-present.txt" "$out/$name-rust.txt" | cut -c1-"${WIDTH:-240}"
