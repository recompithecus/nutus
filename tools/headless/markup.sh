#!/usr/bin/env bash
# markup.sh OUTDIR IMAGE: Markup at rest on IMAGE, at the sizes its layout
# is proved at. Run from the denial-apps root after `cargo build -p markup`.
# Two runs of one build give the same files, so `cmp` tells a change.
set -euo pipefail
out=$1 image=$2
here=$(dirname "$0")
mkdir -p "$out"
# name width height (lp): a unit is 0.9 lp.
while read -r name width height; do
  SETTLE="${SETTLE:-5}" "$here/still.sh" "$out/$name.png" "$width" "$height" -- target/debug/denial-markup "$image"
  echo "$name"
done <<EOF
portrait-540x1123u 486 1011
tight-360x726u 324 653
landscape-1195x469u 1076 422
desk-889x622u 800 560
strip-1067x160u 960 144
EOF
