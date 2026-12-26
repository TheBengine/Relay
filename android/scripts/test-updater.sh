#!/usr/bin/env bash
# Run the updater's own tests on a PC, with the changes it has on a phone.
#
#   android/scripts/test-updater.sh WORK
#
# WORK is a folder made by assemble.sh; its tests are changed to the names of the
# packages for phones.
set -euo pipefail
cd "${1:?say which work folder}/crates/relay-updater/src"
sed -i 's/windows-x64/android-arm64/g; s/-Setup\.exe/.apk/g' tests.rs storage_tests.rs https_tests.rs cache/tests.rs
cd ../../..
export RELAY_TEST_WORK_ROOT=${RELAY_TEST_WORK_ROOT:-$(mktemp -d)}
cargo test --locked -p relay-updater
