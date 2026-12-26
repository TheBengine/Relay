#!/usr/bin/env bash
# Make the source of Relay for Android: the shared source of this repository,
# the changes in android/patches and the files in android/files. Nothing in the
# repository itself is changed.
#
#   android/scripts/assemble.sh WORK
#
# Work in WORK, then take the changes back with save.sh.
set -euo pipefail
work=${1:?say which folder to make}
android=$(cd "$(dirname "$0")/.." && pwd)
[ ! -e "$work" ] || { echo "$work is already there" >&2; exit 1; }
mkdir -p "$work"
work=$(cd "$work" && pwd)

git -C "$android/.." archive HEAD | tar -x -C "$work"
rm -rf "$work/android"
cp -r "$android" "$work/android"
cd "$work"
git init -q
git config core.autocrlf false
# The same bytes as in the archive, also for files with Windows line ends.
echo '* -text' > .git/info/attributes
git add -A -f
git -c user.name=relay -c user.email=relay@localhost commit -qm base
git tag base
shopt -s nullglob
for patch in "$android"/patches/*.patch; do
    git apply --whitespace=nowarn "$patch" || {
        echo "$(basename "$patch") no longer fits: the shared source changed under it" >&2
        exit 1
    }
done
[ ! -d "$android/files" ] || cp -r "$android/files/." .
echo "ready: $work"
