#!/usr/bin/env bash
# Builds and drives tests-page: does `view` still behave like React?
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build.sh tests-page
NODE_PATH="${NODE_PATH:-$(npm root -g)}" node tests-page/run.mjs dist/tests-page "$@"
