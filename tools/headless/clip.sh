#!/usr/bin/env bash
# clip.sh OUTDIR PORTRAIT.mp4 [DESK.mp4]: Clip's stills at the sizes its
# layout is proved at, each in the states the brief shows. Run from the
# denial-apps root after `cargo build -p clip` (a debug build: it reads
# CLIP_SCENE, see apps/clip/src/ui/scenes.rs). Needs ffmpeg on PATH.
set -euo pipefail
out=$1 portrait=$2 desk=${3:-$2}
here=$(dirname "$0")
mkdir -p "$out"
# name width height (lp; a unit is 0.9 lp) recording scene
while read -r name width height recording scene; do
  file=$portrait
  [ "$recording" = desk ] && file=$desk
  CLIP_SCENE=$scene SETTLE="${SETTLE:-5}" "$here/still.sh" "$out/$name.png" "$width" "$height" -- target/debug/denial-clip "$file"
  echo "$name"
done <<EOF
P-540x1123u-editor 486 1011 portrait at4
P-540x1123u-timed-selected 486 1011 portrait redact+arrow-selected+at4
P-540x1123u-timed-ghost 486 1011 portrait arrow-selected+at8
P-540x1123u-shows 486 1011 portrait arrow-selected+at4+shows
P-540x1123u-trimmed 486 1011 portrait trim+at4
P-540x1123u-many 486 1011 portrait many+at4
P-540x1123u-crop 486 1011 portrait crop
P-540x1123u-sound-off 486 1011 portrait sound-off
P-540x1123u-share 486 1011 portrait share
P-540x1123u-share-gif 486 1011 portrait arrow+share-gif
P-540x1123u-text 486 1011 portrait text
P-540x1123u-desk-clip 486 1011 desk at4
N-432x893u-editor 389 804 portrait at4
N-432x893u-timed-selected 389 804 portrait redact+arrow-selected+at4
N-432x893u-share 389 804 portrait share
NL-956x402u-editor 860 362 portrait at4
A-360x726u-editor 324 653 portrait at4
A-360x726u-timed-selected 324 653 portrait arrow-selected+at4
A-360x726u-shows 324 653 portrait arrow-selected+at4+shows
PL-1195x469u-editor 1076 422 portrait at4
PL-1195x469u-timed-selected 1076 422 portrait arrow-selected+at4
PL-1195x469u-share 1076 422 portrait share
PLK-1195x271u-text 1076 244 portrait text
B-796x290u-editor 716 261 portrait at4
E-1280x771u-editor 1152 694 desk at4
E-1280x771u-timed-selected 1152 694 desk arrow-selected+at4
E2-889x622u-editor 800 560 desk at4
E2-889x622u-share 800 560 desk share
H-267x356u-editor 240 320 portrait at4
H-267x356u-timeline-open 240 320 portrait at4+timeline-open
J-1067x160u-editor 960 144 desk at4
K-500x160u-editor 450 144 desk at4
EOF
