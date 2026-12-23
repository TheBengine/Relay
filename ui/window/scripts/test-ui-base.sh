#!/usr/bin/env bash
# scripts/test-ui-base.sh [<area> [<test>]]: moving, placing, scrolling, dragging, dragging_panes, dragging_popouts, look; all at once without a name.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build.sh ui-base-tests
export NODE_PATH="${NODE_PATH:-$(npm root -g)}" PAGE=dist/ui-base-tests ONLY="${2:-}"
run() { node --input-type=module -e "const h = await import('./crates/ui-base-tests/run/harness.mjs'); await import('./crates/ui-base-tests/run/$1.mjs'); await h.done()"; }
if [ -n "${1:-}" ]; then run "$1"; exit; fi
jobs=(); for area in moving placing scrolling dragging dragging_panes dragging_popouts look; do run "$area" & jobs+=($!); done
failed=0; for job in "${jobs[@]}"; do wait "$job" || failed=1; done; exit $failed
