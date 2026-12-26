#!/usr/bin/env bash
# Start Relay on a running emulator (or a phone allowed for testing), sign in to a
# server on this PC, read and write a message, and take pictures of each step.
#
#   android/scripts/try.sh APK SERVER OUT
#
# APK is a debug build, SERVER is relay-server from this repository, OUT gets the
# pictures and the logs. Needs adb, Node and Playwright.
set -euo pipefail
apk=$(realpath "$1") server=$(realpath "$2")
mkdir -p "$3"
out=$(cd "$3" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
app=io.github.thebengine.relay.debug

data=$(mktemp -d)
"$server" --bind 127.0.0.1 --port 4700 --udp-port 0 --data "$data" --name "The Commons" > "$out/server.log" 2>&1 &
running=$!
finish() {
    kill $running 2>/dev/null || true
    adb exec-out screencap -p > "$out/last.png" || true
    adb logcat -d > "$out/phone.log" || true
    adb exec-out run-as $app sh -c 'cat files/data/*/logs/*' > "$out/relay.log" 2>/dev/null || true
    rm -rf "$data"
}
trap finish EXIT
for _ in $(seq 50); do curl -fs http://127.0.0.1:4700/api/health > /dev/null && break; sleep 0.2; done
python3 - "$here/../../scripts/test-web-ui.py" <<'END'
import importlib.util, sys
place, sys.argv = sys.argv[1], ["test-web-ui.py"]
spec = importlib.util.spec_from_file_location("web_ui", place)
web_ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(web_ui)
server = web_ui.Server(4700)
server.seed()
server.say("Hello from the server side.")
END

adb logcat -c || true
adb install -r -g "$apk"
adb reverse tcp:4700 tcp:4700
adb shell am start -W -n "$app/io.github.thebengine.relay.MainActivity"
node "$here/try.mjs" "$app" http://127.0.0.1:4700 "$out"
