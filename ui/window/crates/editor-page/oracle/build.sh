#!/usr/bin/env bash
# oracle/build.sh <out>: the present window's text field alone (TypeScript, Lexical), to compare with.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$(mkdir -p "$1" && cd "$1" && pwd); tools=${EDITOR_TOOLS:-/tmp/ed}
mkdir -p "$tools"; cd "$tools"
[ -d node_modules/esbuild ] || { npm init -y >/dev/null; npm i esbuild tiny-invariant clsx mobx mobx-react-lite react@19 react-dom@19 @preact/signals-core >/dev/null; }
cp "${RW_HOME:-/tmp/rw/kit}/src/fluxer_app/pkgs/markdown_parser/markdown_parser.wasm" "$out/parser.wasm"
EDITOR_TOOLS="$tools" node "$here/build.mjs" "$out"
