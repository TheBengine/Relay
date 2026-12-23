#!/usr/bin/env bash
# scripts/window.sh [--release]: builds the Rust window into dist/window, the folder relay-web serves.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build.sh app "$@" --out dist/app
python3 scripts/page.py "${RW_HOME:-/tmp/rw/kit}/web" dist/app dist/window app
