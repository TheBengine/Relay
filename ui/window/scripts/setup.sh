#!/usr/bin/env bash
# Makes a fresh cloud container ready to work on the Rust window, in about two
# minutes. Safe to run again: what is there stays.
#
# In $RW_HOME (default /tmp/rw/kit):
#   src/        the present window's TypeScript with Relay's changes (what is carried over)
#   libs/       the npm packages whose behaviour matters (floating-ui, lexical, framer-motion, ...)
#   web/        the present window, built from the commit of main in PRESENT below (docs/FOLLOWING.md)
#   reference/  404 screens of it, as it was in release 2.1.0: the elements and a picture of each
#   inventory.json  every file of src/ that is needed, by package (read with scripts/files.py)
#   bin/        relay-server and relay-web of the same commit (debug builds), wasm-bindgen, wasm-opt
#
# A container set up before PRESENT changed: remove web/, bin/ and run this again.
set -euo pipefail
export RW_HOME="${RW_HOME:-/tmp/rw/kit}"
FROM="${RW_FROM:-/mnt/project-files}"
PRESENT=main-28fea39e
mkdir -p "$RW_HOME"; cd "$RW_HOME"

unpack() { # <name> <folder that shows it is there> [<folder of the kit>]
	local from="$FROM/rust-window/kit/${3:-.}"
	[ -e "$2" ] && return
	cat "$from/$1.tar.xz.part"* > "$1.tar.xz"
	grep " $1.tar.xz\$" "$from/SHA256" | sha256sum -c --quiet
	tar xJf "$1.tar.xz"; rm "$1.tar.xz"
}
reference() {
	[ -e reference/friends ] && return
	mkdir -p reference.new; cat "$FROM/rust-window/inventory/reference.tgz.part"* | tar xz -C reference.new
	[ -e reference.new/reference ] && mv reference.new/reference reference && rmdir reference.new || mv reference.new reference
}
cp "$FROM/rust-window/inventory/inventory.json" .
jobs=(); unpack src src & jobs+=($!); unpack libs libs & jobs+=($!); unpack bin bin "$PRESENT" & jobs+=($!)
unpack web web "$PRESENT" & jobs+=($!); reference & jobs+=($!); rustup target add wasm32-unknown-unknown >/dev/null 2>&1 & jobs+=($!)
for job in "${jobs[@]}"; do wait "$job"; done
pgrep -x Xvfb >/dev/null || { setsid Xvfb :99 -screen 0 1600x1000x24 >/dev/null 2>&1 & }
echo "ready in $RW_HOME: $(ls | tr '\n' ' ')"
