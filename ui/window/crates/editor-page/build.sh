#!/usr/bin/env bash
# build.sh <out>: the Rust text field alone on a page, for drive.mjs. The search field reads queries with
# tokenize.js from the page of oracle/build.sh, if there is one.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
"$here/../../scripts/build.sh" editor-page --out "$1"
cp "$here/entry.js" "$1/"
read=${EDITOR_TOOLS:-/tmp/ed}/oracle/dist/tokenize.js
[ ! -f "$read" ] || cp "$read" "$1/"
