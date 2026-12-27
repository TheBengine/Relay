#!/usr/bin/env bash
# Take the changes made in a work folder (see assemble.sh) back into android/.
#
#   android/scripts/save.sh WORK
set -euo pipefail
work=$(cd "${1:?say which work folder}" && pwd)
android=$(cd "$(dirname "$0")/.." && pwd)

cd "$work"
rm -rf "$android/patches" "$android/files"
mkdir -p "$android/patches" "$android/files"
patch() { # name, places
    local name=$1
    shift
    # Text that is the same at every run, whatever the settings of git are.
    git diff --binary --no-color --no-ext-diff --full-index base -- "$@" > "$android/patches/$name.patch"
}
patch client Cargo.lock crates/relay-client
patch updater crates/relay-updater
patch opus vendor/audiopus_sys
patch sound vendor/cpal-0.15.3
patch iroh-helper iroh-helper
find "$android/patches" -empty -delete
git ls-files --others --exclude-standard -z -- crates iroh-helper vendor |
    while IFS= read -r -d '' name; do
        mkdir -p "$android/files/$(dirname "$name")"
        cp "$name" "$android/files/$name"
    done
left=$(git diff --name-only base -- . ':!Cargo.lock' ':!crates/relay-client' ':!crates/relay-updater' ':!vendor/audiopus_sys' ':!vendor/cpal-0.15.3' ':!iroh-helper' ':!android')
if [ -n "$left" ]; then
    echo "changed, but in no patch:" $left >&2
    exit 1
fi
echo "saved: $android"
