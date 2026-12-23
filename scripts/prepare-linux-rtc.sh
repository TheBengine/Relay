#!/usr/bin/env bash
# What it takes to build the app with calls and video on Linux, for tests only:
# LiveKit's WebRTC, the compiler that was made with, and a LiveKit server.
#
#   scripts/prepare-linux-rtc.sh FOLDER     then: . FOLDER/env.sh
#
# Then build and run the tests that need a real video server:
#
#   cargo test --locked --no-run -p relay-client --bin relay
#   python3 scripts/test-rtc-linux.py --sfu FOLDER/livekit-server ...
#
# Needs curl, unzip and xz, and for the build libasound2-dev, libglib2.0-dev and
# libxcb1-dev. An x64 PC only.
set -euo pipefail
folder=${1:?say which folder to use}
mkdir -p "$folder"
folder=$(cd "$folder" && pwd)

fetch() { # name, checksum, address
    curl -fsSL --retry 3 -o "$folder/$1" "$3"
    echo "$2  $folder/$1" | sha256sum --check --quiet
}

if [ ! -e "$folder/env.sh" ]; then
    fetch webrtc.zip b167adad5291cea0e4d66a0454d9d52d2ad714e6b0ed70f4410317d3ebde70c5 \
        https://github.com/livekit/rust-sdks/releases/download/webrtc-89d790b/webrtc-linux-x64-release.zip &
    webrtc=$!
    # The system's compiler and C++ library do not match that WebRTC.
    fetch clang.tar.xz de584381536aa5ba2403033c4f8b70f3c39c2e5d7fa87c953b7fd8bfbba0ee2a \
        https://commondatastorage.googleapis.com/chromium-browser-clang/Linux_x64/clang-llvmorg-23-init-10931-g20b6ec66-11.tar.xz &
    clang=$!
    fetch livekit.tar.gz c25a3e45fb922e9a93c6443d10c0ed041ba64342097e38632331736630283165 \
        https://github.com/livekit/livekit/releases/download/v1.13.10/livekit_1.13.10_linux_amd64.tar.gz
    wait $webrtc
    wait $clang
    unzip -q -o "$folder/webrtc.zip" -d "$folder"
    mkdir -p "$folder/clang"
    tar -xJf "$folder/clang.tar.xz" -C "$folder/clang"
    tar -xzf "$folder/livekit.tar.gz" -C "$folder" livekit-server
    rm "$folder/webrtc.zip" "$folder/clang.tar.xz" "$folder/livekit.tar.gz"
    cat > "$folder/env.sh" <<END
export LK_CUSTOM_WEBRTC=$folder/linux-x64-release
export CC=$folder/clang/bin/clang CXX=$folder/clang/bin/clang++ AR=$folder/clang/bin/llvm-ar
export RUSTFLAGS="-Clinker=$folder/clang/bin/clang -Clink-arg=-fuse-ld=lld"
export CMAKE_POLICY_VERSION_MINIMUM=3.5
END
fi
echo "ready: . $folder/env.sh"
