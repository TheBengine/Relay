#!/usr/bin/env bash
# scripts/ship.sh <built present window> <work folder>: builds this window for a release and puts it beside the
# present one, for scripts/build-web-ui.sh. Fetches the two tools it needs into the work folder.
set -euo pipefail
cd "$(dirname "$0")/.."
web="$(cd "$1" && pwd)"; mkdir -p "$2"; work="$(cd "$2" && pwd)"
toolchain=1.97.0 # .github/actions/rust-build
bindgen=0.2.130 # Cargo.lock
binaryen=version_132
binaryen_sum=195ddc94f9bc89f45abdabb0b9eea86023d727ba90eac8b35b80f2544fc30572

export RUSTUP_TOOLCHAIN="$toolchain" CARGO_INCREMENTAL=0
rustup toolchain install "$toolchain" --profile minimal --target wasm32-unknown-unknown >/dev/null
tools="$work/window-tools/bin"
if ! "$tools/wasm-bindgen" --version 2>/dev/null | grep -qF "$bindgen"; then
	cargo install --quiet --locked wasm-bindgen-cli --version "$bindgen" --root "$work/window-tools"
fi
if ! "$tools/wasm-opt" --version 2>/dev/null | grep -qF "$binaryen"; then
	curl -sSfL --retry 3 "https://github.com/WebAssembly/binaryen/releases/download/$binaryen/binaryen-$binaryen-x86_64-linux.tar.gz" -o "$work/binaryen.tgz"
	echo "$binaryen_sum  $work/binaryen.tgz" | sha256sum -c --quiet
	tar xzf "$work/binaryen.tgz" -C "$work" "binaryen-$binaryen/bin/wasm-opt"
	mv "$work/binaryen-$binaryen/bin/wasm-opt" "$tools/"
	rm -r "$work/binaryen.tgz" "$work/binaryen-$binaryen"
fi
rm -rf "$work/window-app"
PATH="$tools:$PATH" RW_HOME=/nowhere scripts/build.sh app --release --out "$work/window-app"
python3 scripts/page.py "$web" "$work/window-app" "$web" app
python3 scripts/licences.py "$web/NOTICE-libraries.txt"
