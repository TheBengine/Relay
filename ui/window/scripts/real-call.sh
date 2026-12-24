#!/usr/bin/env bash
# A real call between two Relay programs on Linux, see compare/real-call.js and "A real call" in docs/COMPARED.md.
#   REAL_BIN=<folder with relay-web and relay-server> REAL_SFU=<livekit-server> scripts/real-call.sh <name> <alex' web folder> <mira's web folder> [--only <step>[,<step>]]
# relay-web is main's with compare/rig/real/imitated-devices.patch, built with the video part:
#   scripts/prepare-linux-rtc.sh F; . F/env.sh; cargo build -p relay-client --bin relay-web --no-default-features \
#     --features relay-client/native-rtc,relay-client/web-ui-loopback
# Needs root (Alex' Relay gets a user of its own, to cut its network), pulseaudio, alsa plugins, espeak-ng and ffmpeg.
set -euo pipefail
name=$1 alex=$(realpath "$2") mira=$(realpath "$3"); shift 3; cd "$(dirname "$0")/.."
export RIG_PORT=${RIG_PORT:-55200} RIG_DIR=/tmp/real-call-$name REAL_DIR=/tmp/real-call-$name-devices REAL_BIN NODE_PATH=${NODE_PATH:-$(npm root -g)} RIG_MIRA=$mira
export RIG_BIN=$REAL_DIR/bin RELAY_RTC_URL=ws://127.0.0.1:$RIG_PORT RELAY_RTC_API_URL=http://127.0.0.1:$((RIG_PORT + 5)) RELAY_RTC_API_KEY=relay-test RELAY_RTC_API_SECRET=$(openssl rand -hex 32)
rm -rf "$REAL_DIR" "compare/out/real/$name"; mkdir -p "$RIG_BIN"; chmod 755 "$REAL_DIR"; ln -s "$REAL_BIN/relay-server" "$RIG_BIN/"; cp compare/rig/real/relay-web "$RIG_BIN/"
cat > "$REAL_DIR/livekit.yaml" <<END
port: $((RIG_PORT + 5))
bind_addresses: ["127.0.0.1"]
rtc: {tcp_port: $((RIG_PORT + 6)), udp_port: $((RIG_PORT + 7)), use_external_ip: false, enable_loopback_candidate: true, node_ip: 127.0.0.1}
keys: {relay-test: "$RELAY_RTC_API_SECRET"}
END
"$REAL_SFU" --config "$REAL_DIR/livekit.yaml" > "$REAL_DIR/sfu.log" 2>&1 & sfu=$!
marks=(-t mangle -A OUTPUT -o lo -m owner --uid-owner 12001 -p); own=("!" --sport $((RIG_PORT + 1)) -j CONNMARK --set-mark 7)
for kind in tcp udp; do iptables "${marks[@]}" $kind "${own[@]}"; done
end() {
	kill -9 $sfu || true; kill ${call:-} $(cat "$REAL_DIR"/pulse/pid 2>/dev/null) 2>/dev/null || true; compare/rig/stop.sh || true
	while iptables -D INPUT -i lo -m connmark --mark 7 -j DROP 2>/dev/null; do :; done
	for kind in tcp udp; do iptables -t mangle -D OUTPUT -o lo -m owner --uid-owner 12001 -p $kind "${own[@]}"; done
}
trap end EXIT
REAL_UP="compare/rig/up.sh $alex" timeout 1700 node compare/real-call.js --port "$RIG_PORT" --out "compare/out/real/$name" "$@" & call=$!
wait $call
