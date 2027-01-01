#!/usr/bin/env bash
# keyring-login.sh TEST-BINARY: the move to the PIN when a `login` keyring
# is already there, as on asama after the install (the PIN hand-off made
# it). Each scenario gets a fresh gnome-keyring 50 on a private bus, D-Bus
# activated as on the phone; the move is killed (abort) around Cleared and
# Created, checked after each stop, then finished and checked. Needs dbus
# and gnome-keyring on PATH. Test secrets only.
set -eu
binary=$(realpath "$1")
status=0
scenario() {
  export SCENARIO=$1
  export HOME=$(mktemp -d)
  export XDG_RUNTIME_DIR="$HOME/run" XDG_DATA_HOME="$HOME/data" XDG_CONFIG_HOME="$HOME/config" XDG_STATE_HOME="$HOME/state"
  unset GNOME_KEYRING_CONTROL DISPLAY WAYLAND_DISPLAY
  mkdir -pm700 "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_STATE_HOME/denial" "$HOME/services" "$HOME/pam.d"
  : > "$HOME/pam.d/denial-pin"
  export PAM_DIR=$HOME/pam.d KEYRING_LIVE=1
  printf 'record-1' > "$XDG_STATE_HOME/denial/lock-pin"
  printf '[D-BUS Service]\nName=org.freedesktop.secrets\nExec=%s --start --foreground --components=secrets\n' "$(command -v gnome-keyring-daemon)" > "$HOME/services/org.freedesktop.secrets.service"
  cat > "$HOME/bus.conf" <<CONF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:tmpdir=$HOME</listen><servicedir>$HOME/services</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
CONF
  echo "== $SCENARIO"
  timeout 300 dbus-run-session --config-file="$HOME/bus.conf" -- bash -ec "$2" _ "$binary" || status=1
  rm -rf "$HOME"
}
T='t() { out=$("$1" --ignored --exact "keyring::to_pin::login_tests::$2" --nocapture --test-threads=1 2>&1) || { echo "$out" | grep -q "stopping at" && { echo "$out" | grep "stopping at" | sed "s/^/  /"; return 1; }; echo "$out" | grep -E "panicked|left|right|called" | sed "s/^/  FAIL /"; status=1; return 1; }; echo "$out" | grep -E "stopping|complete:" | sed "s/^/  /"; }
'
STOPS='t "$1" live_login_setup
for step in BackedUp Cleared Created CopiedOne; do
  MOVE_STOP=$step t "$1" live_login_move || [ $? -eq 1 ]
  STATE=before t "$1" live_login_check
done
t "$1" live_login_move
STATE=moved t "$1" live_login_check'
for s in empty items other-empty; do scenario $s "$T$STOPS"; done
scenario other "$T"'t "$1" live_login_setup
EXPECT=other-pin t "$1" live_login_move
STATE=before t "$1" live_login_check
for step in Cleared Created CopiedOne; do
  OTHER=1111 MOVE_STOP=$step t "$1" live_login_move || [ $? -eq 1 ]
  STATE=before t "$1" live_login_check
done
OTHER=1111 t "$1" live_login_move
STATE=moved t "$1" live_login_check'
exit $status
