#!/usr/bin/env bash
# scripts/oracle.sh <area>: bundles crates/ui-base-tests/oracle/<area>.tsx, which uses components of the present
# window from $RW_HOME/src, into target/oracle/<area>.js, so that a test can show both in one page and compare.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}"
tools="$RW_HOME/oracle"; mkdir -p "$tools"
exec 9>"$tools/.lock"; flock 9 # several areas are tested at once, and npm cannot fetch into one folder twice at a time
[ -d "$tools/node_modules/react-dnd-accessible-backend" ] || (cd "$tools" && npm init -y >/dev/null && npm i --silent --no-fund --no-audit esbuild react@19.3.1 react-dom@19.3.1 mobx@7.1.8 mobx-react-lite@5.1.4 clsx @bufbuild/protobuf @csstools/css-tokenizer \
	react-dnd@16.0.1 dnd-core@16.0.1 react-dnd-html5-backend@16.0.1 react-dnd-multi-backend@9.0.0 react-dnd-accessible-backend@2.1.0)
[ -d "$tools/node_modules/tabbable" ] || (cd "$tools" && npm i --silent --no-fund --no-audit tabbable@6)
[ -d "$tools/node_modules/lodash" ] || (cd "$tools" && npm i --silent --no-fund --no-audit lodash@4)
flock -u 9
node crates/ui-base-tests/oracle/build.mjs "$1"
