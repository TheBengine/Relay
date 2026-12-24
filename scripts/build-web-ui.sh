#!/usr/bin/env bash
# Builds the folder relay-web serves: Fluxer's client at a fixed commit with
# Relay's changes, plus emoji images and notices. See ui/fluxer/UPSTREAM.md.
#
#   scripts/build-web-ui.sh --out <folder> [--archive <web.zip>]
#       [--source <fluxer checkout>] [--work <folder>] [--previous-only]
#   scripts/build-web-ui.sh --check [--source <fluxer checkout>] [--work <folder>]
#
# --check writes no interface: it applies the changes, type checks the whole
# client with them and runs the tests in ui/fluxer/relay. A patch that no
# longer fits, or a call to something Fluxer's version does not have, fails
# here instead of in a shipped window.
#
# The folder holds both of Relay's windows: Fluxer's client (index.html) and,
# beside it, the one written in Rust (index-rust.html, from ui/window), which
# uses the same pictures, sounds and styles. Relay shows the second one and has
# the first to go back to. --previous-only leaves the second out.
#
# --archive also packs the folder into the one file a shipped Relay carries
# beside relay-web (web.zip); relay-web reads either form.
set -euo pipefail

FLUXER_REPOSITORY="https://github.com/fluxerapp/fluxer"
FLUXER_COMMIT="506ff4b13bdfb99083528349f93ae8c495844063"
PNPM_VERSION="11.27.0"
VITEST_VERSION="5.1.2"

repo="$(cd "$(dirname "$0")/.." && pwd)"
out=""
source=""
archive=""
check=""
previous_only=""
work="${TMPDIR:-/tmp}/relay-web-ui"
while [ $# -gt 0 ]; do
	case "$1" in
		--out) out="$2"; shift 2 ;;
		--source) source="$2"; shift 2 ;;
		--archive) archive="$2"; shift 2 ;;
		--work) work="$2"; shift 2 ;;
		--check) check=1; shift ;;
		--previous-only) previous_only=1; shift ;;
		*) echo "unknown option: $1" >&2; exit 2 ;;
	esac
done
[ -n "$out$check" ] || { echo "usage: $0 --out <folder> [--source <fluxer checkout>] [--work <folder>]" >&2; exit 2; }

if [ -z "$source" ]; then
	source="$work/fluxer"
	if [ ! -d "$source/.git" ]; then
		mkdir -p "$source"
		git -C "$source" init --quiet
		git -C "$source" remote add origin "$FLUXER_REPOSITORY"
	fi
	git -C "$source" fetch --quiet --depth 1 origin "$FLUXER_COMMIT"
	git -C "$source" checkout --quiet --force FETCH_HEAD
fi
[ "$(git -C "$source" rev-parse HEAD)" = "$FLUXER_COMMIT" ] || {
	echo "the Fluxer checkout is not at $FLUXER_COMMIT" >&2
	exit 1
}

# Start from Fluxer's files as committed, so a second run applies cleanly.
git -C "$source" checkout --quiet --force HEAD -- fluxer_app packages
rm -rf "$source/fluxer_app/src/relay"

while IFS= read -r patch; do
	echo "applying ${patch#"$repo"/}"
	git -C "$source" apply --whitespace=nowarn "$patch"
done < <(find "$repo/ui/fluxer-patches" -name '*.patch' | LC_ALL=C sort)
cp -R "$repo/ui/fluxer/overrides/." "$source/"
if [ -n "$(ls -A "$repo/ui/fluxer/relay" 2>/dev/null)" ]; then
	mkdir -p "$source/fluxer_app/src/relay"
	cp -R "$repo/ui/fluxer/relay/." "$source/fluxer_app/src/relay/"
	# Fluxer's app has no test runner; --check brings one.
	[ -n "$check" ] || find "$source/fluxer_app/src/relay" \( -name '*.test.ts' -o -name '*.test.tsx' \) -delete
fi

# Fluxer's name is not taken: where a text names the product outright, it
# says Relay. Only translations change, never the keys they are found by.
rename_product() {
	python3 - "$source/fluxer_app/src/features/i18n/locales" <<'PY'
import pathlib, sys
changed = 0
for path in sorted(pathlib.Path(sys.argv[1]).glob("*/messages.po")):
    lines, in_text = path.read_text(encoding="utf-8").split("\n"), False
    for index, line in enumerate(lines):
        if line.startswith("msgstr"):
            in_text = True
        elif not line.startswith('"'):
            in_text = False
        if in_text and "Fluxer" in line:
            lines[index] = line.replace("Fluxer", "Relay")
            changed += 1
    path.write_text("\n".join(lines), encoding="utf-8")
print(f"product name replaced in {changed} translated lines")
PY
}

# Relay's own strings exist only in English after the extract. Translations
# for them live in ui/fluxer/relay/locales/<lang>.po (plain msgid/msgstr
# pairs, msgctxt where the source has one) and are merged into the client's
# catalogue for that language: an entry that is already there gets the
# translation, a new one is appended.
merge_relay_locales() {
	python3 - "$repo/ui/fluxer/relay/locales" "$source/fluxer_app/src/features/i18n/locales" <<'PY'
import pathlib, re, sys

def entries(text):
    """(msgctxt, msgid) -> (first line, end line, msgstr first line) per entry."""
    lines = text.split("\n")
    found, index = {}, 0
    def value(start):
        parts, at = [lines[start].split(" ", 1)[1]], start + 1
        while at < len(lines) and lines[at].startswith('"'):
            parts.append(lines[at])
            at += 1
        return "".join(part.strip()[1:-1] for part in parts), at
    while index < len(lines):
        context = None
        if lines[index].startswith("msgctxt "):
            context, after = value(index)
            if after < len(lines) and lines[after].startswith("msgid "):
                start, index = index, after
            else:
                index = after
                continue
        elif lines[index].startswith("msgid "):
            start = index
        else:
            index += 1
            continue
        key, after = value(index)
        if after < len(lines) and lines[after].startswith("msgstr "):
            _, end = value(after)
            found[(context, key)] = (start, end, after)
            index = end
        else:
            index = after
    return lines, found

source, target = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
for ours in sorted(source.glob("*.po")) if source.is_dir() else []:
    catalogue = target / ours.stem / "messages.po"
    if not catalogue.is_file():
        sys.exit(f"{ours.name}: the client has no language {ours.stem}")
    our_lines, our_entries = entries(ours.read_text(encoding="utf-8"))
    lines, known = entries(catalogue.read_text(encoding="utf-8"))
    replaced, added, edits = 0, 0, []
    for key, (start, end, text_at) in our_entries.items():
        if not key[1]:
            continue  # the header entry
        translation = our_lines[text_at:end]
        if key in known:
            _, known_end, known_text = known[key]
            edits.append((known_text, known_end, translation))
            replaced += 1
        else:
            edits.append((len(lines), len(lines), [""] + our_lines[start:end]))
            added += 1
    for at, end, new in sorted(edits, key=lambda edit: edit[0], reverse=True):
        lines[at:end] = new
    catalogue.write_text("\n".join(lines), encoding="utf-8")
    print(f"{ours.stem}: {replaced} Relay texts translated in place, {added} added")
PY
}

(
	cd "$source/fluxer_app"
	corepack "pnpm@$PNPM_VERSION" install --frozen-lockfile --ignore-scripts --filter 'fluxer_app...'
	bash ../tools/ci/run.sh build-app-wasm
	# Relay's own strings are not in Fluxer's catalogues; without this the
	# production build shows message ids for them.
	corepack "pnpm@$PNPM_VERSION" exec lingui extract --locale en-US
	rename_product
	merge_relay_locales
	corepack "pnpm@$PNPM_VERSION" codegen
	if [ -n "$check" ]; then
		# Tests first: vitest is not a dependency of the client, so their
		# files must be gone before the type check. RelayVoiceEngine.test.ts
		# and others import the client's own packages from here.
		corepack "pnpm@$PNPM_VERSION" dlx "vitest@$VITEST_VERSION" run --root src/relay
		find src/relay \( -name '*.test.ts' -o -name '*.test.tsx' \) -delete
		corepack "pnpm@$PNPM_VERSION" exec tsc --noEmit
		exit 0
	fi
	# Shown in the settings footer: Relay's own version instead of Fluxer's
	# "Canary ... dev" label for an unlabelled build.
	relay_version="$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$repo/Cargo.toml" | head -n 1)"
	BUILD_CHANNEL=stable BUILD_VERSION="${relay_version:-dev}" \
		corepack "pnpm@$PNPM_VERSION" exec rspack build --mode production
)
if [ -n "$check" ]; then
	echo "patches, tests and types are fine"
	exit 0
fi

rm -rf "$out"
mkdir -p "$out/static"
cp -R "$source/fluxer_app/dist/." "$out/"
# Source maps are for debugging only and a fifth of the size.
find "$out" -name '*.map' -delete
cp -R "$source/fluxer_static/emoji" "$out/static/emoji"
# The page shell names the product and its icons outside the bundle.
sed -i 's#<title>Fluxer</title>#<title>Relay</title>#' "$out/index.html"
cp "$repo/ui/fluxer/page/manifest.json" "$out/manifest.json"
mkdir -p "$out/static/web"
for icon in favicon-32x32 apple-touch-icon android-chrome-192x192 android-chrome-512x512; do
	cp "$repo/crates/relay-client/assets/relay.png" "$out/static/web/$icon.png"
done
cp "$repo/ui/fluxer/NOTICE.md" "$out/NOTICE.md"
cp "$source/LICENSE" "$out/LICENSE"
printf '%s\n' "$FLUXER_COMMIT" > "$out/FLUXER_COMMIT"
[ -f "$out/index.html" ] || { echo "the build left no index.html" >&2; exit 1; }
if [ -z "$previous_only" ]; then
	"$repo/ui/window/scripts/ship.sh" "$out" "$work"
	[ -f "$out/index-rust.html" ] || { echo "the build left no index-rust.html" >&2; exit 1; }
fi
echo "interface files written to $out"
if [ -n "$archive" ]; then
	# Fixed order and dates, so the same input gives the same file.
	python3 - "$out" "$archive" <<'PY'
import os, sys, zipfile
folder, archive = sys.argv[1], sys.argv[2]
names = sorted(
    os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/")
    for base, _, files in os.walk(folder)
    for name in files
)
stored = (".woff2", ".png", ".webp", ".avif", ".mp3", ".ogg", ".gz", ".jpg")
with zipfile.ZipFile(archive, "w") as out:
    for name in names:
        info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
        info.external_attr = 0o644 << 16
        info.compress_type = zipfile.ZIP_STORED if name.endswith(stored) else zipfile.ZIP_DEFLATED
        with open(os.path.join(folder, name), "rb") as file:
            out.writestr(info, file.read(), compresslevel=9)
print(f"{len(names)} files packed into {archive}")
PY
fi
