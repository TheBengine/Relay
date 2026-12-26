#!/usr/bin/env bash
# Start the installed Relay in a desktop session of its own, without a screen,
# and see that its window comes up. Pictures of it go to FOLDER.
#
#   linux/scripts/try.sh FOLDER
#
# Needs xvfb, openbox, dbus-x11, gnome-keyring, pulseaudio, xdotool and
# imagemagick.
set -euo pipefail
shots=${1:?say where the pictures go}
mkdir -p "$shots"
shots=$(cd "$shots" && pwd)
home=$(mktemp -d)
export HOME=$home XDG_RUNTIME_DIR=$home/run XDG_CONFIG_HOME= XDG_DATA_HOME= DISPLAY=:93
mkdir -m 700 "$XDG_RUNTIME_DIR"
Xvfb :93 -screen 0 1400x900x24 > /dev/null 2>&1 &
screen=$!
trap 'kill $screen 2> /dev/null || true; rm -rf "$home"' EXIT
sleep 2

shots=$shots dbus-run-session -- bash -euo pipefail -c '
    printf "test\n" | gnome-keyring-daemon --unlock --components=secrets > /dev/null
    pulseaudio --start --exit-idle-time=-1 2> /dev/null
    openbox > /dev/null 2>&1 &
    desktop=$!
    /opt/relay/relay &
    relay=$!
    log=$HOME/.local/share/relay/logs/relay.log
    for _ in $(seq 60); do
        grep -qs "the interface is up" "$log" && break
        kill -0 $relay || break
        sleep 1
    done
    sleep 3
    import -window root "$shots/start.png"
    cp "$log" "$shots/relay.log" || true
    grep "the interface is up" "$log"
    # It starts with the PC from now on, as on Windows.
    grep -F "/opt/relay/relay" "$HOME/.config/autostart/relay.desktop"
    kill $relay
    wait $relay || true
    pulseaudio --kill || true
    kill $desktop
'
echo "Relay started"
