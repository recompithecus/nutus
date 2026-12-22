#!/usr/bin/env bash
# keyring-live.sh TEST-BINARY: the keyring prompter against gnome-keyring on
# a private session bus, with a monitor on that bus. Passes when the
# prompter's live test passes and no password crossed the bus as text.
# Needs dbus (dbus-run-session, dbus-monitor) and gnome-keyring on PATH;
# build the binary with `cargo test -p polkit --no-run`.
set -eu
binary=$(realpath "$1")
export HOME=$(mktemp -d)
trap 'rm -rf "$HOME"' EXIT
export XDG_RUNTIME_DIR="$HOME/run" XDG_DATA_HOME="$HOME/data" XDG_CONFIG_HOME="$HOME/config" \
  XDG_CACHE_HOME="$HOME/cache" XDG_DATA_DIRS="$HOME/data" XDG_STATE_HOME="$HOME/state"
unset GNOME_KEYRING_CONTROL DISPLAY WAYLAND_DISPLAY
mkdir -pm700 "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME"
export KEYRING_LIVE=1
timeout 60 dbus-run-session -- bash -ec '
dbus-monitor --session > "$HOME/bus.log" 2>&1 &
monitor=$!
G_MESSAGES_DEBUG=all gnome-keyring-daemon --foreground --components=secrets > "$HOME/daemon.log" 2>&1 &
daemon=$!
sleep 0.5
status=0
"$1" --ignored --exact agent::keyring::live_tests::gnome_keyring_through_the_prompter --nocapture || status=$?
sleep 0.3
kill "$monitor" "$daemon" 2>/dev/null || :
[ -n "${KEEP_LOG:-}" ] && cp "$HOME/bus.log" "$HOME/daemon.log" "$KEEP_LOG"/
echo "bus messages seen: $(grep -c "^method call\|^signal\|^method return" "$HOME/bus.log")"
echo "PerformPrompt calls: $(grep -c "member=PerformPrompt" "$HOME/bus.log")"
echo "PromptReady calls: $(grep -c "member=PromptReady" "$HOME/bus.log")"
for word in account-pass not-mine; do
  if grep -q -- "$word" "$HOME/bus.log"; then echo "LEAK: $word crossed the bus as text"; status=1; fi
done
grep -q "sx-aes-1" "$HOME/bus.log" && echo "the exchange crossed as sx-aes-1"
exit $status
' _ "$binary"
