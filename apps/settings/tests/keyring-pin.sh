#!/usr/bin/env bash
# keyring-pin.sh TEST-BINARY: the move to the PIN against gnome-keyring 50
# on a private bus, the Secret Service D-Bus activated as on a phone. The
# move is stopped (abort, as a kill) after each step in turn; after every
# stop one complete keyring must be the default; then it finishes. Then the
# keyring's password follows a PIN change and removal. A bus monitor checks
# that no secret crossed as text. Needs dbus and gnome-keyring on PATH.
set -eu
binary=$(realpath "$1")
export HOME=$(mktemp -d)
trap 'rm -rf "$HOME"' EXIT
export XDG_RUNTIME_DIR="$HOME/run" XDG_DATA_HOME="$HOME/data" XDG_CONFIG_HOME="$HOME/config" XDG_STATE_HOME="$HOME/state"
unset GNOME_KEYRING_CONTROL DISPLAY WAYLAND_DISPLAY
mkdir -pm700 "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_STATE_HOME/denial" "$HOME/services" "$HOME/pam.d"
: > "$HOME/pam.d/denial-pin"
export PAM_DIR=$HOME/pam.d KEYRING_LIVE=1
printf 'record-1' > "$XDG_STATE_HOME/denial/lock-pin"
daemon=$(command -v gnome-keyring-daemon)
printf '[D-BUS Service]\nName=org.freedesktop.secrets\nExec=%s --start --foreground --components=secrets\n' "$daemon" > "$HOME/services/org.freedesktop.secrets.service"
cat > "$HOME/bus.conf" <<CONF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:tmpdir=$HOME</listen><servicedir>$HOME/services</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
CONF
timeout 300 dbus-run-session --config-file="$HOME/bus.conf" -- bash -ec '
t() { "$1" --ignored --exact "keyring::to_pin::tests::$2" --nocapture --test-threads=1 2>&1 | grep -E "stopping|complete:|test result|thread|  left|  right|called" | sed "s/^/  /" || true; }
dbus-monitor --session > "$HOME/bus.log" 2>&1 &
t "$1" live_setup_the_old_keyring
MOVE_HANG=CopiedOne t "$1" live_move_hangs
t "$1" live_one_complete_keyring
for step in Opened BackedUp Cleared Created CopiedOne Copied Checked Defaulted Removed; do
  MOVE_STOP=$step t "$1" live_move
  t "$1" live_one_complete_keyring
done
t "$1" live_move
t "$1" live_moved
t "$1" live_change_follows_the_pin
t "$1" live_forgotten_pin
ls -l "$XDG_STATE_HOME/denial/keyring-backup" "$XDG_DATA_HOME/keyrings" | grep -v "^total"
sleep 0.3; kill %1 2>/dev/null || :
for s in account-pass 2580 1357 sk-test-9c1e sk-test-4f2a; do grep -q -- "\"$s" "$HOME/bus.log" && echo "LEAK: $s on the bus as text"; done
echo "monitor: $(grep -c "member=ChangeWithMasterPassword" "$HOME/bus.log") changes, $(grep -c "member=CreateWithMasterPassword" "$HOME/bus.log") creates, all secrets in dh-ietf1024 sessions: $(grep -c "dh-ietf1024" "$HOME/bus.log") opened"
' _ "$binary"
