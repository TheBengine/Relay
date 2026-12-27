#!/usr/bin/env bash
# Build Relay for Android.
#
#   android/scripts/build.sh BUILD WEB_ZIP [arm64] [x64]
#
# BUILD keeps what was fetched and compiled, so that a second run is quick.
# WEB_ZIP is the interface (scripts/build-web-ui.sh --archive). arm64 is every
# phone sold for years; x64 is only for an emulator.
#
# RELAY_KIND is the build type of app/build.gradle.kts: tryout (the default),
# debug or release. The package ends up in BUILD/packages. A release is not signed
# yet and has a package.json beside it (see "Giving out a version" in README.md).
#
# Needs Rust 1.97 with the targets aarch64-linux-android and x86_64-linux-android,
# JDK 17 or newer, Gradle 8.14, curl, unzip, python3, cmake, and ANDROID_HOME with
# platform 36, build tools 36 and the NDK below.
set -euo pipefail
build=${1:?say which folder to build in} web=$(realpath "${2:?say where the interface is}")
shift 2
[ $# -gt 0 ] || set -- arm64
mkdir -p "$build"
build=$(cd "$build" && pwd)
android=$(cd "$(dirname "$0")/.." && pwd)
ndk=${ANDROID_NDK_HOME:-${ANDROID_HOME:?}/ndk/28.2.13676358}
tools=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
kind=${RELAY_KIND:-tryout}

echo "== source"
rm -rf "$build/work"
"$android/scripts/assemble.sh" "$build/work"
work=$build/work
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$work/Cargo.toml")
RELAY_BUILD_SEQUENCE=${RELAY_BUILD_SEQUENCE:-$(date -u +%Y%m%d%H%M%S)}
# Android installs only a higher number over a lower one: minutes since 2026 began.
s=$RELAY_BUILD_SEQUENCE
code=${RELAY_VERSION_CODE:-$((($(date -u -d "${s:0:8} ${s:8:2}:${s:10:2}:${s:12:2}" +%s) - 1767225600) / 60))}
case $kind in
    release) features=released ;;
    debug) features=android-test ;;
    *) features= ;;
esac
# Relay's account service, as in a release for a PC. Not a secret.
export RELAY_ACCOUNT_ISSUER=${RELAY_ACCOUNT_ISSUER:-https://relay-accounts.tail787aee.ts.net/realms/relay-accounts}
export RELAY_ACCOUNT_CLIENT_ID=${RELAY_ACCOUNT_CLIENT_ID:-relay-desktop}

made=$build/made
rm -rf "$made"
mkdir -p "$made/assets/web" "$made/lib"

export ANDROID_NDK_HOME=$ndk CARGO_INCREMENTAL=0 RELAY_BUILD_SEQUENCE
for phone in "$@"; do
    case $phone in
        arm64) target=aarch64-linux-android abi=arm64-v8a zip=81880a4cda27474497ac5277e841ae110ede73e81d0e767606de4bdace8ac82c ;;
        x64) target=x86_64-linux-android abi=x86_64 zip=f10f1c7615906d56c41c6206805669d28f3c905ecca57e7b5ab624601655fb1d ;;
        *) echo "$phone is neither arm64 nor x64" >&2; exit 1 ;;
    esac
    echo "== WebRTC with Relay's frame encryption ($phone)"
    if ! cmp -s "$android/scripts/patch-webrtc.sh" "$build/patched-$phone"; then
        archive=$build/webrtc-$phone.zip
        [ -e "$archive" ] || curl -fsSL --retry 5 --retry-all-errors -C - -o "$archive" \
            "https://github.com/livekit/rust-sdks/releases/download/webrtc-89d790b/webrtc-android-$phone-release.zip"
        echo "$zip  $archive" | sha256sum --check --quiet
        rm -rf "$build/webrtc-$phone" "$build/rtc-$phone"
        mkdir "$build/webrtc-$phone"
        unzip -q "$archive" -d "$build/webrtc-$phone"
        "$work/android/scripts/patch-webrtc.sh" "$build/webrtc-$phone/android-$phone-release" "$ndk" "$build/rtc-$phone"
        rm -rf "$build/webrtc-$phone" "$archive"
        cp "$android/scripts/patch-webrtc.sh" "$build/patched-$phone"
    fi

    echo "== Relay ($phone)"
    lower=${target//-/_} upper=$(tr a-z- A-Z_ <<< "$target")
    export NDK_CLANG=$tools/${target}26-clang LK_CUSTOM_WEBRTC=$build/rtc-$phone
    export "CARGO_TARGET_${upper}_LINKER=$work/android/scripts/relay-clang"
    export "CC_$lower=$NDK_CLANG" "CXX_$lower=$NDK_CLANG++" "AR_$lower=$tools/llvm-ar" "RANLIB_$lower=$tools/llvm-ranlib"
    profile=${RELAY_PROFILE:-release}
    (cd "$work" && cargo build --profile "$profile" --locked --target "$target" --target-dir "$build/target" -p relay-client --lib --features "$features")
    mkdir "$made/lib/$abi"
    "$tools/llvm-strip" -o "$made/lib/$abi/librelay_android.so" \
        "$build/target/$target/${profile/#dev/debug}/librelay_android.so"
    echo "== the connection between homes ($phone)"
    cargo build --release --locked --manifest-path "$work/iroh-helper/Cargo.toml" --target "$target" --target-dir "$build/target-iroh"
    # A program, but Android unpacks and runs only what is named like a library.
    cp "$build/target-iroh/$target/release/relay-iroh" "$made/lib/$abi/librelay_iroh.so"
    cp "$build/rtc-$phone/libwebrtc.jar" "$made/webrtc.jar"
done

echo "== the app"
unzip -q "$web" -d "$made/assets/web"
# Relay's newer window has no layout for a phone yet; the previous one has.
"$android/scripts/phone-web.py" "$made/assets/web"
(cd "$work/android" && gradle --no-daemon -q "-Prelay.made=$made" "-Prelay.version=$version" \
    "-Prelay.build=$code" ":app:assemble${kind^}" $([ "$kind" != debug ] || echo :app:assembleFriend :app:assembleNewer))
rm -rf "$build/packages"
mkdir "$build/packages"
cp "$work/android/app/build/outputs/apk/$kind/"*.apk "$build/packages/relay-android-$kind.apk"
if [ "$kind" = debug ]; then
    for one in friend newer; do
        cp "$work/android/app/build/outputs/apk/$one/"*.apk "$build/packages/relay-android-$one.apk"
    done
fi
if [ "$kind" = release ]; then
    revision=$(git -C "$android" rev-parse HEAD)
    changed=$([ -z "$(git -C "$android/.." status --porcelain)" ] && echo false || echo true)
    printf '{"client_build": {"version": "%s", "sequence": "%s", "git_revision": "%s", "git_dirty": %s}, "assets": {}}\n' \
        "$version" "$RELAY_BUILD_SEQUENCE" "$revision" "$changed" > "$build/packages/package.json"
fi
ls -l "$build/packages"
