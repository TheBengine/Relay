#!/usr/bin/env bash
# scripts/join.sh <branch>...: takes other threads' branches into this one, checks that everything still
# builds and the tests pass, then pushes. Stops at the first conflict or fault and leaves it to be solved.
set -euo pipefail
cd "$(dirname "$0")/.."
git diff --quiet && git diff --cached --quiet || { echo "commit your own changes first" >&2; exit 2; }
git fetch -q origin main:refs/remotes/origin/main
for branch in "$@"; do
	git fetch -q origin "$branch"
	# Against the main it stands on: a branch that started from a newer main brings that along.
	outside=$(git diff --name-only "$(git merge-base FETCH_HEAD origin/main)" FETCH_HEAD -- "$(git rev-parse --show-toplevel)" ':(top,exclude)ui/window' ':(top,exclude).github/workflows/rust-window-*' | head)
	[ -z "$outside" ] || { echo "$branch changes files outside ui/window:" "$outside" >&2; exit 3; }
	git merge --no-edit -q FETCH_HEAD || { python3 scripts/union_mods.py && git commit -q --no-edit; } || exit 4
	git log -1 --format='%h %s'
done
python3 scripts/slot_doubles.py
git diff --quiet || git commit -qam 'Window in Rust: slots that two branches brought, once'
cargo check -q --target wasm32-unknown-unknown --workspace 2>&1 | grep -E '^(warning|error)' | sort | uniq -c | sort -rn | head -20 || true
cargo check -q --target wasm32-unknown-unknown --workspace 2>/dev/null
cargo test -q --workspace --exclude tests-page --exclude tests-keys --exclude app 2>&1 | grep -E '^test result|FAILED|panicked|^error' | sort | uniq -c
git push -q
