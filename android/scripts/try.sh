#!/usr/bin/env bash
# Start Relay on a running emulator (or a phone allowed for testing), sign in to a
# server on this PC, read and write a message, make calls, and take pictures of each
# step.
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
# Video goes through LiveKit; both speak TCP, which is what adb carries.
curl -fsSL --retry 5 --retry-all-errors -o "$data/livekit.tar.gz" \
    https://github.com/livekit/livekit/releases/download/v1.13.10/livekit_1.13.10_linux_amd64.tar.gz
echo "c25a3e45fb922e9a93c6443d10c0ed041ba64342097e38632331736630283165  $data/livekit.tar.gz" | sha256sum --check --quiet
tar -xzf "$data/livekit.tar.gz" -C "$data" livekit-server
export RELAY_RTC_API_KEY=relay-test RELAY_RTC_API_SECRET=$(head -c 32 /dev/urandom | sha256sum | cut -c1-64)
export RELAY_RTC_URL=ws://127.0.0.1:4700 RELAY_RTC_API_URL=http://127.0.0.1:4702
cat > "$data/livekit.yaml" <<END
port: 4702
bind_addresses: ["127.0.0.1"]
rtc:
  tcp_port: 4703
  udp_port: 4704
  use_external_ip: false
  enable_loopback_candidate: true
  node_ip: 127.0.0.1
keys:
  $RELAY_RTC_API_KEY: "$RELAY_RTC_API_SECRET"
END
"$data/livekit-server" --config "$data/livekit.yaml" > "$out/livekit.log" 2>&1 &
pictures=$!
mkdir "$data/server"
"$server" --bind 127.0.0.1 --port 4700 --udp-port 0 --data "$data/server" --name "The Commons" > "$out/server.log" 2>&1 &
running=$!
finish() {
    kill $running $pictures ${friends:-} ${services:-} 2>/dev/null || true
    adb exec-out screencap -p > "$out/last.png" || true
    adb logcat -d > "$out/phone.log" || true
    adb exec-out run-as $app sh -c 'cat files/data/*/logs/*' > "$out/relay.log" 2>/dev/null || true
    rm -rf "$data"
    if [ "${GITHUB_ACTIONS:-}" ]; then
        echo "::group::What Relay and Android wrote"
        tail -150 "$out/relay.log" || true
        echo "crashes:"
        adb logcat -d -b crash | tail -80 | cut -c1-300 || true
        grep -E '# (Fatal error|Check failed|last system)' "$out/phone.log" | tail -20 || true
        grep -E 'Killing .*relay|relay.* has died' "$out/phone.log" | tail -20 | cut -c1-300 || true
        grep -E ' [EF] |relay' "$out/phone.log" | grep -v -E 'gfxstream|EGL|OpenGL|AppsFilter|NetworkFactory' | tail -80 | cut -c1-300 || true
        echo "::endgroup::"
        # Small copies in the log, for whoever cannot fetch the run's files.
        echo "::group::Pictures"
        for one in "$out"/*.png; do
            convert "$one" -resize 420x -quality 60 "$data.jpg" 2>/dev/null || continue
            echo "picture-start $(basename "$one" .png)"; base64 -w 4000 "$data.jpg"; echo picture-end
        done
        rm -f "$data.jpg"
        echo "::endgroup::"
    fi
}
trap finish EXIT
for _ in $(seq 50); do curl -fs http://127.0.0.1:4700/api/health > /dev/null && break; sleep 0.2; done
python3 - "$here/../../scripts/test-web-ui.py" "$data/people.json" <<'END'
import importlib.util, json, sys
people = sys.argv.pop()
place, sys.argv = sys.argv[1], ["test-web-ui.py"]
spec = importlib.util.spec_from_file_location("web_ui", place)
web_ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(web_ui)
server = web_ui.Server(4700)
server.seed()
server.say("Hello from the server side.")
# Friends may call each other.
alex = server.call("POST", "/api/login", payload={"username": "Alex", "password": web_ui.PASSWORD})["token"]
who = {token: server.call("GET", "/api/bootstrap", token)["user"]["id"] for token in (alex, server.mira)}
server.call("POST", f"/api/friends/{who[alex]}", server.mira)
server.call("POST", f"/api/friends/{who[server.mira]}", alex)
json.dump({"mira": server.mira, "alexId": who[alex], "room": server.voice}, open(people, "w"))
END

adb logcat -c || true
# A slow emulator's own complaints would cover Relay.
adb shell settings put global hide_error_dialogs 1
# The setting is for new ones. One from while the phone started goes with its app.
adb shell dumpsys window windows | sed -n 's/.*Application Not Responding: \([A-Za-z0-9_.]*\).*/\1/p' | sort -u |
    while read -r stuck; do adb shell am force-stop "$stuck" < /dev/null; done
adb install -r -g "$apk"
# Somebody to be in a call with: the same app under another name.
friend=$(dirname "$apk")/relay-android-friend.apk
adb install -r -g "$friend"
# A person is asked for these; the test looks at that too.
for one in RECORD_AUDIO CAMERA; do adb shell pm revoke $app android.permission.$one; done
for port in 4700 4703; do adb reverse tcp:$port tcp:$port; done
adb shell am start -W -n "$app/io.github.thebengine.relay.MainActivity"
node "$here/try.mjs" "$app" http://127.0.0.1:4700 "$out"
python3 "$here/away.py" "$app" "$out"
# It became root for a while, which ends the ways to this PC.
for port in 4700 4703; do adb reverse tcp:$port tcp:$port; done
adb shell am start -W -n "$app/io.github.thebengine.relay.MainActivity"
node "$here/try-call.mjs" "$app" http://127.0.0.1:4700 "$out" "$data/people.json" "${app%.debug}.friend"

# Signing in with a Relay account, and an update, on a Relay that starts afresh.
adb shell pm uninstall "${app%.debug}.friend" > /dev/null
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml")
python3 "$here/update-services.py" "$data/update" "$(dirname "$apk")/relay-android-newer.apk" "$version" 4720 \
    > "$out/services.log" 2>&1 &
services=$!
for _ in $(seq 100); do [ -s "$data/update/issuer" ] && break; sleep 0.2; done
issuer=$(cat "$data/update/issuer")
mkdir "$data/friends"
RELAY_ACCOUNT_ISSUER=$issuer RELAY_ACCOUNT_COMMUNITY_URL=http://127.0.0.1:4710 "$server" --bind 127.0.0.1 --port 4710 \
    --udp-port 0 --data "$data/friends" --name Friends --people > "$out/friends.log" 2>&1 &
friends=$!
adb shell pm clear $app
adb shell pm grant $app android.permission.POST_NOTIFICATIONS
for port in 4710 4720 "$(sed 's/.*:\([0-9]*\).*/\1/' <<< "$issuer")"; do adb reverse "tcp:$port" "tcp:$port"; done
# The browser as somebody has it who used it before.
adb shell "echo '_ --disable-fre --no-first-run --no-default-browser-check' > /data/local/tmp/chrome-command-line"
adb shell am set-debug-app --persistent com.android.chrome
adb shell am force-stop com.android.chrome
own=/data/data/$app/files
adb shell "run-as $app mkdir -p $own/test-feed"
put() { adb shell "run-as $app sh -c 'cat > $own/$1'" < "$2"; }
put test-feed/root.json "$data/update/root.json"
put test-feed/policy.json "$data/update/policy.json"
cat > "$data/test-env" <<END
RELAY_ACCOUNT_ISSUER=$issuer
RELAY_PEOPLE_URL=http://127.0.0.1:4710
RELAY_DEV_BROWSER=$own/opened
RELAY_TEST_FEED=$own/test-feed
END
put test-env "$data/test-env"
adb shell am start -W -n "$app/io.github.thebengine.relay.MainActivity"
node "$here/try-update.mjs" "$app" "$out" || { cat "$out/services.log"; exit 1; }

# The connection between homes, run by the app's own user: it must reach a relay on
# the internet, or nobody could join a friend's server at home.
libraries=$(adb shell dumpsys package $app | tr -d '\r' | sed -n 's/^ *legacyNativeLibraryDir=//p' | head -1)
libraries=$libraries/$(adb shell getprop ro.product.cpu.abi | tr -d '\r' | sed 's/arm64-v8a/arm64/')
token=$(head -c 24 /dev/urandom | base64 | tr -d '/+=')only-for-this-test
adb shell "run-as $app sh -c 'RELAY_IROH_CONTROL_TOKEN=$token exec $libraries/librelay_iroh.so --state-dir /data/data/$app/files/try-iroh'" \
    > "$out/iroh.log" 2>&1 &
for _ in $(seq 50); do grep -q control_url "$out/iroh.log" && break; sleep 0.2; done
cat "$out/iroh.log"
port=$(sed -n 's/.*127.0.0.1:\([0-9]*\).*/\1/p' "$out/iroh.log" | head -1)
adb forward tcp:4711 "tcp:$port"
curl -sS --max-time 60 -H "Authorization: Bearer $token" -H 'Content-Type: application/json' \
    -d '{"peer_port":4700,"udp_port":4701,"ingress_token":"'"$token"'"}' http://127.0.0.1:4711/host > "$out/iroh.json"
python3 - "$out/iroh.json" <<'END'
import json, sys
answer = json.load(open(sys.argv[1]))
print("the phone's way in:", answer.get("relay_url"), "and", len(answer.get("direct", [])), "direct addresses", answer.get("error", ""))
sys.exit(not answer.get("relay_url"))
END
