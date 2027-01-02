#!/usr/bin/env bash
# still.sh OUT.png WIDTH HEIGHT [SCALE] -- COMMAND...
#
# One still of an app's window, with no screen: a headless sway whose one
# output is WIDTH x HEIGHT lp at SCALE (default 2), COMMAND as its only
# window, full screen, and grim after the window settled. An app's unit is
# 1.125 lp (denial_look::APP_ZOOM), so a 540 x 1123 u window is 608 x 1263.
#
# Everything is drawn in software (pixman for sway, lavapipe for the app),
# so a still needs no GPU and comes out the same on every host. Needs sway,
# grim and Mesa's lavapipe: LVP_ICD names its ICD file.
#
# Environment: SETTLE (seconds to wait before the still, default 3),
# STILL_KEEP=1 keeps the session's log beside OUT.
set -euo pipefail
out=$1 width=$2 height=$3
shift 3
scale=2
if [ "${1:-}" != "--" ]; then scale=$1; shift; fi
shift
dir=$(mktemp -d)
trap 'kill "${sway:-0}" 2>/dev/null || true; wait 2>/dev/null || true; [ -n "${STILL_KEEP:-}" ] && cp "$dir/log" "$out.log" 2>/dev/null; rm -rf "$dir"' EXIT
px_w=$(awk "BEGIN{print int($width * $scale + 0.5)}") px_h=$(awk "BEGIN{print int($height * $scale + 0.5)}")
cat >"$dir/config" <<EOF
output HEADLESS-1 mode ${px_w}x${px_h} scale $scale bg #000000 solid_color
default_border none
focus_follows_mouse no
for_window [app_id=".*"] fullscreen enable
EOF
export XDG_RUNTIME_DIR="$dir" WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export XDG_CONFIG_HOME="$dir/config-home" XDG_STATE_HOME="$dir/state" XDG_CACHE_HOME="$dir/cache"
unset WAYLAND_DISPLAY DISPLAY
sway -c "$dir/config" >"$dir/log" 2>&1 &
sway=$!
for _ in $(seq 50); do
  socket=$(find "$dir" -maxdepth 1 -name 'wayland-*' ! -name '*.lock' | head -1)
  [ -n "$socket" ] && break
  sleep 0.1
done
[ -n "${socket:-}" ] || { echo "still.sh: sway did not start" >&2; cat "$dir/log" >&2; exit 1; }
export WAYLAND_DISPLAY=$(basename "$socket")
[ -n "${LVP_ICD:-}" ] && export VK_ICD_FILENAMES="$LVP_ICD" VK_DRIVER_FILES="$LVP_ICD"
"$@" >>"$dir/log" 2>&1 &
app=$!
sleep "${SETTLE:-3}"
if ! kill -0 "$app" 2>/dev/null; then echo "still.sh: the app left before the still" >&2; tail -20 "$dir/log" >&2; exit 1; fi
grim "$out"
kill "$app" 2>/dev/null || true
