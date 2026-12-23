#!/usr/bin/env bash
# gallery/run.sh [<beginning of scene names>] [--pictures <folder>] [--show]: shows each control
# twice, the present window's own (TypeScript, from the kit) and the Rust one, gives both the
# same clicks and keys (steps/*.mjs) and compares elements, focus, callbacks and pixels.
#
# A scene: original/scenes/<area>.tsx and crates/gallery/src/<area>.rs under the same name.
# --rust or --original builds only that side again; --none neither.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}" NODE_PATH="${NODE_PATH:-$(npm root -g)}" GALLERY_HOME="${GALLERY_HOME:-/tmp/rw/gallery}"
build="rust original"; args=()
for a in "$@"; do case "$a" in --rust) build=rust ;; --original) build=original ;; --none) build="" ;; *) args+=("$a") ;; esac; done
if ! cmp -s gallery/original/package.json "$GALLERY_HOME/package.json"; then
	mkdir -p "$GALLERY_HOME"; cp gallery/original/package.json "$GALLERY_HOME/"
	(cd "$GALLERY_HOME" && npm install --ignore-scripts --no-audit --no-fund --legacy-peer-deps --loglevel error)
fi
out="$PWD/dist/gallery"
if [ ! -e "$out/page/assets/window.css" ] || [ scripts/page.py -nt "$out/page/assets/window.css" ]; then mkdir -p "$out/empty"; python3 scripts/page.py "$RW_HOME/web" "$out/empty" "$out/page" none >/dev/null; fi
jobs=()
case "$build" in *original*) node gallery/original/build.mjs "$out/original.js" & jobs+=($!) ;; esac
case "$build" in *rust*) scripts/build.sh gallery --out "$out/rust" & jobs+=($!) ;; esac
for job in "${jobs[@]}"; do wait "$job"; done
node gallery/run.mjs "$out" ${args[@]+"${args[@]}"}
