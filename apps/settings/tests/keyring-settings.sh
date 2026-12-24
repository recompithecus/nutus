#!/usr/bin/env bash
# keyring-settings.sh TEST-BINARY: Settings saves a key into gnome-keyring on
# a private session bus with a monitor on it. Passes when the test passes
# and the key never crossed the bus as text. Needs dbus and gnome-keyring on
# PATH; build the binary with `cargo test -p settings --no-run`.
set -eu
binary=$(realpath "$1")
export HOME=$(mktemp -d)
trap 'rm -rf "$HOME"' EXIT
export XDG_RUNTIME_DIR="$HOME/run" XDG_DATA_HOME="$HOME/data" XDG_CONFIG_HOME="$HOME/config"
unset GNOME_KEYRING_CONTROL DISPLAY WAYLAND_DISPLAY
mkdir -pm700 "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME"
export KEYRING_LIVE=1
timeout 60 dbus-run-session -- bash -ec '
dbus-monitor --session > "$HOME/bus.log" 2>&1 &
monitor=$!
printf fixture-password | gnome-keyring-daemon --unlock --components=secrets > /dev/null
sleep 0.3
status=0
"$1" --ignored --exact keyring::tests::saves_a_key_sealed_and_reads_only_its_ending --nocapture || status=$?
sleep 0.3
kill "$monitor" 2>/dev/null || :
grep -q "dh-ietf1024-sha256-aes128-cbc-pkcs7" "$HOME/bus.log" && echo "the key crossed in the DH session"
if grep -q -- "sk-test-9c1e" "$HOME/bus.log"; then echo "LEAK: the key crossed the bus as text"; status=1; fi
grep -q "string \"9c1e\"" "$HOME/bus.log" && echo "only its last four crossed, as an attribute"
exit $status
' _ "$binary"
