#!/usr/bin/env bash
# scripts/build.sh <crate> [--release] [--out <folder>]: cargo, wasm-bindgen and (for a release) wasm-opt.
# KEEP_NAMES=1 keeps the names of functions in a release, for a profile (compare/switch.js).
# Uses wasm-bindgen (the version in Cargo.lock) and wasm-opt from $RW_HOME/bin, see scripts/setup.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
crate="$1"; shift
profile=dev; out=""
while [ $# -gt 0 ]; do case "$1" in --release) profile=release; shift ;; --out) out="$2"; shift 2 ;; *) echo "unknown: $1" >&2; exit 2 ;; esac; done
out="${out:-dist/$crate}"; folder=debug; [ $profile = release ] && folder=release
PATH="${RW_HOME:-/tmp/rw/kit}/bin:$PATH"
# What the settings window calls itself: the version of Relay.
export RELAY_WINDOW_VERSION="${RELAY_WINDOW_VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' ../../Cargo.toml | head -n 1)}"
cargo build --quiet --target wasm32-unknown-unknown --profile $profile -p "$crate"
target="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/$folder/${crate//-/_}.wasm"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript $([ $profile = dev ] && echo --keep-debug) --out-dir "$out" "$target"
if [ $profile = release ]; then
	# The features are named one by one: "-all" writes a form that Chromium does not load.
	file="$out/${crate//-/_}_bg.wasm"
	wasm-opt -O3 ${KEEP_NAMES:+-g} --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --enable-simd "$file" -o "$file.opt" && mv "$file.opt" "$file"
fi
