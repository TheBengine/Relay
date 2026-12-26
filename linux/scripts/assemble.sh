#!/usr/bin/env bash
# Make the source of Relay for Linux: the shared source of this repository,
# the changes in linux/patches and the files in linux/files. Nothing in the
# repository itself is changed.
#
#   linux/scripts/assemble.sh WORK
#
# Work in WORK, then take the changes back with save.sh.
set -euo pipefail
work=${1:?say which folder to make}
linux=$(cd "$(dirname "$0")/.." && pwd)
[ ! -e "$work" ] || { echo "$work is already there" >&2; exit 1; }
mkdir -p "$work"
work=$(cd "$work" && pwd)

git -C "$linux/.." archive HEAD | tar -x -C "$work"
rm -rf "$work/linux"
cp -r "$linux" "$work/linux"
cd "$work"
git init -q
git config core.autocrlf false
# The same bytes as in the archive, also for files with Windows line ends.
echo '* -text' > .git/info/attributes
git add -A -f
git -c user.name=relay -c user.email=relay@localhost commit -qm base
git tag base
for patch in "$linux"/patches/*.patch; do
    git apply --whitespace=nowarn "$patch" || {
        echo "$(basename "$patch") no longer fits: the shared source changed under it" >&2
        exit 1
    }
done
cp -r "$linux/files/." .
echo "ready: $work"
