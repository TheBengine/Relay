#!/usr/bin/env bash
# build.sh <out>: the Rust text field alone on a page, for drive.mjs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
"$here/../../scripts/build.sh" editor-page --out "$1"
cp "$here/entry.js" "$1/"
