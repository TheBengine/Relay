#!/usr/bin/env bash
# scripts/oracle.sh <area>: bundles crates/ui-base-tests/oracle/<area>.tsx, which uses components of the present
# window from $RW_HOME/src, into $RW_HOME/oracle/<area>.js, so that a test can show both in one page and compare.
set -euo pipefail
cd "$(dirname "$0")/.."
export RW_HOME="${RW_HOME:-/tmp/rw/kit}"
tools="$RW_HOME/oracle"; mkdir -p "$tools"
[ -d "$tools/node_modules/@csstools/css-tokenizer" ] || (cd "$tools" && npm init -y >/dev/null && npm i --silent --no-fund --no-audit esbuild react@19.3.1 react-dom@19.3.1 mobx@7.1.8 mobx-react-lite@5.1.4 clsx @bufbuild/protobuf @csstools/css-tokenizer)
[ -d "$tools/node_modules/tabbable" ] || (cd "$tools" && npm i --silent --no-fund --no-audit tabbable@6)
node crates/ui-base-tests/oracle/build.mjs "$1"
