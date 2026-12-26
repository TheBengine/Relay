#!/usr/bin/env bash
# Puts Relay's reviewed frame encryption into the Linux WebRTC, as
# scripts/prepare-webrtc.ps1 does for Windows: one object of the library is
# compiled again from vendor/relay-frame-crypto and replaced. The folder with
# the original is not changed.
#
#   linux/scripts/patch-webrtc.sh ORIGINAL CLANG RESULT
set -euo pipefail
base=$(realpath "$1") clang=$(realpath "$2") result=$(realpath -m "$3")
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source=$here/../../vendor/relay-frame-crypto/frame_crypto_transformer.cc
reviewed=8a503241ff05068bafcdc496f9e44e56b726714221a510aa16d422de50976ecd
# The library inside webrtc-linux-x64-release.zip, webrtc-89d790b.
library=daa499c9769ac884380dff248a533b8d1adb9a6c33e1a04f8e605dc0012bcb21
member=frame_crypto_transformer.o
echo "$reviewed  $source" | sha256sum --check --quiet
echo "$library  $base/lib/libwebrtc.a" | sha256sum --check --quiet
[ ! -e "$result" ] || { echo "$result is there already" >&2; exit 1; }
work=$(mktemp -d "$(dirname "$result")/webrtc-XXXXXX")
trap 'rm -rf "$work"' EXIT
cp -r "$base" "$work/sdk"

# The same settings the library itself was made with.
defines=$(sed -n 's/^defines = //p' "$base/webrtc.ninja" | head -1 | sed 's/-DWEBRTC_LIBRARY_IMPL//')
include=$base/include
eval "flags=($defines)"
flags+=(-c -O2 -fPIC -std=c++20 -fno-exceptions -fvisibility=hidden -fvisibility-inlines-hidden
    -ftrivial-auto-var-init=pattern -fstack-protector-strong -Wno-everything -nostdinc++
    "-isystem$include/third_party/libc++/src/include" "-isystem$include/third_party/libc++abi/src/include"
    "-I$include/buildtools/third_party/libc++" "-I$include" "-I$include/third_party/abseil-cpp"
    "-I$include/third_party/boringssl/src/include")
"$clang/bin/clang++" "${flags[@]}" -o "$work/$member" "$source"

archive=$work/sdk/lib/libwebrtc.a
ar=$clang/bin/llvm-ar
[ "$("$ar" t "$archive" | grep -cx "$member")" = 1 ] || { echo "the object is not there once" >&2; exit 1; }
# This library has its own BoringSSL, whose names start with LK_ so that they
# never mix with another one in the same program.
"$clang/bin/llvm-nm" --defined-only --extern-only --format=just-symbols "$archive" 2>/dev/null | sort -u > "$work/given"
needs() { "$clang/bin/llvm-nm" --undefined-only --format=just-symbols "$work/$member" | sort -u; }
comm -12 <(needs | sed 's/^/LK_/' | sort -u) "$work/given" | sed 's/^LK_\(.*\)$/\1 LK_\1/' > "$work/names"
"$clang/bin/llvm-objcopy" --redefine-syms="$work/names" "$work/$member"
# What others call must be the same before and after.
symbols() { "$clang/bin/llvm-nm" --defined-only --extern-only --format=just-symbols "$1" | grep FrameCryptor | sort -u; }
(cd "$work" && mkdir old && cd old && "$ar" x "$archive" "$member")
if [ -n "$(comm -23 <(symbols "$work/old/$member") <(symbols "$work/$member"))" ]; then
    echo "the new object lacks something the old one has:" >&2
    comm -23 <(symbols "$work/old/$member") <(symbols "$work/$member") >&2
    exit 1
fi
missing=$(comm -23 <(needs) <(cat "$work/given" <("$clang/bin/llvm-nm" --undefined-only --format=just-symbols \
    "$work/old/$member") | sort -u))
missing=$(grep -v '^mem\(cpy\|set\|move\|cmp\)$' <<< "$missing" || true)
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
