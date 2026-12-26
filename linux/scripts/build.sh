#!/usr/bin/env bash
# Build Relay for Linux and put it into packages.
#
#   linux/scripts/build.sh BUILD [web.zip]
#
# BUILD keeps what was fetched and compiled, so that a second run is quick.
# Without a web.zip the interface is built as well (scripts/build-web-ui.sh).
# The packages work on systems with the same C library as this PC or a newer
# one: build on Ubuntu 22.04 for the widest use.
#
# RELAY_TEST=1 also runs the tests of the Linux parts.
#
# Needs Rust, Go, Node 22, git, curl, unzip, xz, zstd, cmake, nasm, dpkg-deb and the
# packages named in .github/workflows/linux-app.yml. An x64 PC only.
set -euo pipefail
build=${1:?say which folder to build in}
mkdir -p "$build"
build=$(cd "$build" && pwd)
web=${2:-}
[ -z "$web" ] || web=$(realpath "$web")
linux=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$linux/.." && pwd)
electron=45.8.2
mkdir -p "$build/programs"

echo "== source"
rm -rf "$build/work"
"$linux/scripts/assemble.sh" "$build/work"
work=$build/work

echo "== WebRTC with Relay's frame encryption"
bash "$repo/scripts/prepare-linux-rtc.sh" "$build/rtc"
if ! cmp -s "$linux/scripts/patch-webrtc.sh" "$build/patched-by"; then
    rm -rf "$build/rtc/patched"
    "$work/linux/scripts/patch-webrtc.sh" "$build/rtc/linux-x64-release" "$build/rtc/clang" "$build/rtc/patched"
    cp "$linux/scripts/patch-webrtc.sh" "$build/patched-by"
fi

if [ ! -e "$build/electron.zip" ]; then
    curl -fsSL --retry 3 -o "$build/electron.part" \
        "https://github.com/electron/electron/releases/download/v$electron/electron-v$electron-linux-x64.zip"
    mv "$build/electron.part" "$build/electron.zip"
fi

if [ -z "$web" ]; then
    web=$build/web.zip
    [ -e "$web" ] || "$repo/scripts/build-web-ui.sh" --out "$build/web" --archive "$web" --work "$build/web-work"
fi

echo "== the call server"
livekit=$work/components/livekit
if [ ! -e "$build/programs/livekit-server" ]; then
    recipe() { node -p "require('$livekit/recipe.json').$1"; }
    echo "$(recipe patch_sha256)  $livekit/livekit-1.13.10.patch" | sha256sum --check --quiet
    rm -rf "$build/livekit"
    git init -q "$build/livekit"
    git -C "$build/livekit" config core.autocrlf false
    git -C "$build/livekit" fetch -q --depth 1 https://github.com/livekit/livekit "$(recipe commit)"
    git -C "$build/livekit" checkout -q FETCH_HEAD
    git -C "$build/livekit" apply --whitespace=nowarn "$livekit/livekit-1.13.10.patch"
    for name in go.mod go.sum version/version.go; do
        echo "$(recipe "patched_files['$name']")  $build/livekit/$name" | sha256sum --check --quiet
    done
    (cd "$build/livekit" && CGO_ENABLED=0 go build -mod=readonly -trimpath -buildvcs=false \
        -ldflags '-s -w -buildid=' -o "$build/programs/livekit-server" ./cmd/server)
fi

echo "== the network helpers"
(cd "$work/network-helper" && CGO_ENABLED=0 go build -mod=readonly -trimpath -buildvcs=false \
    -tags=ts_omit_webclient -ldflags '-s -w' -o "$build/programs/relay-network" .)
export CARGO_INCREMENTAL=0
cargo build --release --locked --manifest-path "$work/iroh-helper/Cargo.toml" --target-dir "$build/target-iroh"
cp "$build/target-iroh/release/relay-iroh" "$build/programs/"

echo "== Relay"
. "$build/rtc/env.sh"
export LK_CUSTOM_WEBRTC=$build/rtc/patched CARGO_TARGET_DIR=$build/target
RELAY_BUILD_SEQUENCE=${RELAY_BUILD_SEQUENCE:-$(date -u +%Y%m%d%H%M%S)}
export RELAY_BUILD_SEQUENCE
profile=${RELAY_PROFILE:-release}
(cd "$work" && cargo build --profile "$profile" --locked -p relay-client --bin relay &&
    cargo build --profile "$profile" --locked -p relay-server)
if [ -n "${RELAY_TEST:-}" ]; then
    (cd "$work" && dbus-run-session -- cargo test --profile "$profile" --locked -p relay-client --bin relay -- \
        linux:: release_notice camera_watch streamer_mode installation::)
fi
cp "$build/target/$profile/relay" "$build/target/$profile/relay-server" "$build/programs/"

echo "== packages"
rm -rf "$build/notices"
mkdir "$build/notices"
(cd "$work" && for helper in iroh network; do
    python3 scripts/generate-notices.py --helper "$helper" --output "$build/notices/relay-$helper-third-party.txt"
done)
cp "$build/livekit/LICENSE" "$build/notices/livekit-server.txt"
python3 "$linux/scripts/package.py" --work "$work" --programs "$build/programs" --electron "$build/electron.zip" \
    --web "$web" --notices "$build/notices" --sequence "$RELAY_BUILD_SEQUENCE" --output "$build/packages"
