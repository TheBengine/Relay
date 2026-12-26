#!/usr/bin/env bash
# Take the changes made in a work folder (see assemble.sh) back into linux/.
#
#   linux/scripts/save.sh WORK
set -euo pipefail
work=$(cd "${1:?say which work folder}" && pwd)
linux=$(cd "$(dirname "$0")/.." && pwd)

cd "$work"
rm -rf "$linux/patches" "$linux/files"
mkdir -p "$linux/patches" "$linux/files"
patch() { # name, places
    local name=$1
    shift
    # Text that is the same at every run, whatever the settings of git are.
    git diff --binary --no-color --no-ext-diff --full-index base -- "$@" > "$linux/patches/$name.patch"
}
patch client Cargo.lock crates/relay-client
patch protocol crates/relay-protocol
patch network-helper network-helper
patch sound vendor/cpal-0.15.3
git ls-files --others --exclude-standard -z -- crates network-helper vendor |
    while IFS= read -r -d '' name; do
        mkdir -p "$linux/files/$(dirname "$name")"
        cp "$name" "$linux/files/$name"
    done
left=$(git diff --name-only base -- . ':!Cargo.lock' ':!crates/relay-client' ':!crates/relay-protocol' \
    ':!network-helper' ':!vendor/cpal-0.15.3')
if [ -n "$left" ]; then
    echo "changed, but in no patch:" $left >&2
    exit 1
fi
echo "saved: $linux"
