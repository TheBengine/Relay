#!/usr/bin/env bash
# Put the packages into a draft release on GitHub. Only maintainers see a draft.
#
#   linux/scripts/draft-release.sh PACKAGES NUMBER COMMIT
#
# The release is tagged linux-vX.Y.Z-experimental.NUMBER and is a prerelease:
# it never becomes "latest", the update feed for Windows does not know it, and
# Relay on Windows skips its tag. Relay on Linux finds it once it is published.
# A draft with the same tag is replaced, a published release never is.
#
# Needs dpkg-deb and gh with GH_TOKEN and GH_REPO.
set -euo pipefail
packages=${1:?say where the packages are}
number=${2:?say the number of the experimental version}
commit=${3:?say the commit the packages were built from}
linux=$(cd "$(dirname "$0")/.." && pwd)
[[ $number =~ ^[1-9][0-9]{0,3}$ ]] || { echo "the number is 1 or higher, without zeros in front" >&2; exit 1; }
[[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo "the commit is its whole name" >&2; exit 1; }

(cd "$packages" && sha256sum --check --quiet ./*.sha256)
whole=$(dpkg-deb -f "$packages/relay-linux-amd64.deb" Version) # 2.2.0+20261226133000
version=${whole%%+*}
sequence=${whole##*+}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $sequence =~ ^[0-9]{14}$ ]] || { echo "unknown version $whole" >&2; exit 1; }
tag=linux-v$version-experimental.$number

notes=$(mktemp)
trap 'rm -f "$notes"' EXIT
# Relay compares the line "Build:" with its own (update_ui/release_notice.rs).
{ cat "$linux/release-notes.md"; printf '\nBuild: %s-%s\n' "$sequence" "${commit:0:12}"; } > "$notes"

state=$(gh release list --limit 200 --json tagName,isDraft --jq ".[] | select(.tagName == \"$tag\") | .isDraft")
case $state in
    '') ;;
    true) gh release delete "$tag" --yes ;;
    *) echo "$tag is already published: take the next number" >&2; exit 1 ;;
esac
gh release create "$tag" --draft --prerelease --latest=false --target "$commit" \
    --title "Relay for Linux $version, experimental $number" --notes-file "$notes" \
    "$packages"/relay-linux-{amd64.deb,x86_64.pkg.tar.zst,x64.tar.gz}{,.sha256}
echo "draft: $tag"
