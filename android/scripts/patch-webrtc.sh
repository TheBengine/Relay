#!/usr/bin/env bash
# Puts Relay's reviewed frame encryption into the Android WebRTC, as
# scripts/prepare-webrtc.ps1 does for Windows: one object of the library is
# compiled again from vendor/relay-frame-crypto and replaced. The folder with
# the original is not changed.
#
#   android/scripts/patch-webrtc.sh ORIGINAL NDK RESULT
#
# ORIGINAL is android-arm64-release or android-x64-release from LiveKit's
# webrtc-89d790b.
set -euo pipefail
base=$(realpath "$1") tools=$(realpath "$2")/toolchains/llvm/prebuilt/linux-x86_64/bin result=$(realpath -m "$3")
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source=$here/../../vendor/relay-frame-crypto/frame_crypto_transformer.cc
reviewed=8a503241ff05068bafcdc496f9e44e56b726714221a510aa16d422de50976ecd
# The libraries inside webrtc-android-{arm64,x64}-release.zip.
arm64=74b1ce0846d83052a1264cdbf5fbf29cb0ad7edcd0b1831284b7e5f26e403c67
x64=9d7368976cd5883f9b0aab124fc9de9899cef909c0190b0a97594251dff5ad49
library=$(sha256sum "$base/lib/libwebrtc.a" | cut -d' ' -f1)
case $library in
    "$arm64") target=aarch64-linux-android26 ;;
    "$x64") target=x86_64-linux-android26 ;;
    *) echo "this is not the reviewed WebRTC" >&2; exit 1 ;;
esac
member=frame_crypto_transformer.o
echo "$reviewed  $source" | sha256sum --check --quiet
[ ! -e "$result" ] || { echo "$result is there already" >&2; exit 1; }
work=$(mktemp -d "$(dirname "$result")/webrtc-XXXXXX")
trap 'rm -rf "$work"' EXIT
cp -r "$base" "$work/sdk"
# Headers of other projects that nothing of Relay's uses: two thirds of the
# files, which every build would check.
for unused in tflite grpc blink llvm-libc android_toolchain ffmpeg llvm-build eigen3 icu mediapipe; do
    rm -rf "$work/sdk/include/third_party/$unused"
done

# The same settings the library itself was made with. The C++ library is the
# NDK's, which this WebRTC is made for as well.
defines=$(sed -n 's/^defines = //p' "$base/webrtc.ninja" | head -1 | sed 's/-DWEBRTC_LIBRARY_IMPL//')
include=$base/include
eval "flags=($defines)"
flags+=(--target=$target -c -O2 -fPIC -std=c++20 -fno-exceptions -fvisibility=hidden
    -fvisibility-inlines-hidden -ftrivial-auto-var-init=pattern -fstack-protector-strong -Wno-everything
    "-I$include" "-I$include/third_party/abseil-cpp" "-I$include/third_party/boringssl/src/include")

# WebRTC sends encrypted pictures from a thread of its own for each picture
# source. When the source ends while a picture is on its way, that thread lets go
# of it last and waits for its own end: Android then closes the app ("0 ==
# pthread_join" in platform_thread.cc). So somebody else holds it for longer than
# a picture is on its way. Only the last lines of sending a picture change.
python3 -I - "$source" "$work/frame_crypto_transformer.cc" <<'END'
import pathlib, sys
text = pathlib.Path(sys.argv[1]).read_text()
begin = "void FrameCryptorTransformer::encryptFrame(\n"
got = """  if (sink_callback == nullptr) {
    RTC_LOG(LS_WARNING)
        << "FrameCryptorTransformer::encryptFrame() sink_callback is NULL";
"""
assert text.count(begin) == 1 and text.count(got) == 1
text = text.replace(begin, """static void HoldPictureSource(
    webrtc::scoped_refptr<webrtc::TransformedFrameCallback> source) {
  // Never ended, like the program itself.
  static webrtc::Thread* const holder = [] {
    auto thread = webrtc::Thread::Create();
    thread->SetName("PictureSources", nullptr);
    thread->Start();
    return thread.release();
  }();
  holder->PostDelayedTask([source = std::move(source)] {},
                          webrtc::TimeDelta::Seconds(10));
}

""" + begin)
text = text.replace(got, """  if (sink_callback != nullptr &&
      type_ == webrtc::FrameCryptorTransformer::MediaType::kVideoFrame) {
    HoldPictureSource(sink_callback);
  }
""" + got)
pathlib.Path(sys.argv[2]).write_text(text)
END
"$tools/clang++" "${flags[@]}" -o "$work/$member" "$work/frame_crypto_transformer.cc"

archive=$work/sdk/lib/libwebrtc.a
ar=$tools/llvm-ar
[ "$("$ar" t "$archive" | grep -cx "$member")" = 1 ] || { echo "the object is not there once" >&2; exit 1; }
# This library has its own BoringSSL, whose names start with LK_ so that they
# never mix with another one in the same program.
"$tools/llvm-nm" --defined-only --extern-only --format=just-symbols "$archive" 2>/dev/null | sort -u > "$work/given"
needs() { "$tools/llvm-nm" --undefined-only --format=just-symbols "$work/$member" | sort -u; }
comm -12 <(needs | sed 's/^/LK_/' | sort -u) "$work/given" | sed 's/^LK_\(.*\)$/\1 LK_\1/' > "$work/names"
"$tools/llvm-objcopy" --redefine-syms="$work/names" "$work/$member"
# What others call must be the same before and after.
symbols() { "$tools/llvm-nm" --defined-only --extern-only --format=just-symbols "$1" | grep FrameCryptor | sort -u; }
(cd "$work" && mkdir old && cd old && "$ar" x "$archive" "$member")
if [ -n "$(comm -23 <(symbols "$work/old/$member") <(symbols "$work/$member"))" ]; then
    echo "the new object lacks something the old one has:" >&2
    comm -23 <(symbols "$work/old/$member") <(symbols "$work/$member") >&2
    exit 1
fi
# The system and the NDK's C++ library give the rest when Relay is linked,
# which refuses anything still missing.
missing=$(comm -23 <(needs | grep -E 'webrtc|EVP|AES|absl' || true) "$work/given")
[ -z "$missing" ] || { echo "nothing gives the new object:" $missing >&2; exit 1; }
"$ar" r "$archive" "$work/$member"
"$ar" s "$archive"
[ "$("$ar" t "$archive" | grep -cx "$member")" = 1 ] || { echo "the object was not replaced" >&2; exit 1; }
(cd "$work" && mkdir new && cd new && "$ar" x "$archive" "$member" && cmp "$member" "$work/$member")

python3 -I - "$work/sdk" "$library" "$reviewed" "$here/patch-webrtc.sh" <<'END'
import hashlib, json, pathlib, sys
sdk, base, patch, recipe = pathlib.Path(sys.argv[1]), *sys.argv[2:]
digest = lambda path: hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
files = {str(path.relative_to(sdk)): digest(path) for path in sorted(sdk.rglob("*")) if path.is_file()}
(sdk / "relay-frame-crypto.json").write_text(json.dumps({
    "schema": 1, "patch": "relay-frame-iv-v1", "base_library_sha256": base, "patch_sha256": patch,
    "recipe_sha256": digest(recipe),
    "library_sha256": files["lib/libwebrtc.a"], "files": files}))
END
mv "$work/sdk" "$result"
echo "ready: $result"
