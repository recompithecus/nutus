#!/usr/bin/env bash
# clip-export.sh WORKDIR SAMPLE.mp4: real saves through Clip's window, with
# no finger: a debug build takes its edits from CLIP_SCENE, saves and
# closes. Then the written files are read back with ffprobe and by frames.
# Run from the denial-apps root after `cargo build -p clip`. SAMPLE is the
# mock-up's 14 s, 1216 x 2688 recording with sound. Needs ffmpeg, ffprobe,
# wl-copy and ImageMagick on PATH. Prints one line a check; exits 1 when
# one fails.
set -uo pipefail
work=$1 sample=$2
here=$(dirname "$0")
rm -rf "$work"; mkdir -p "$work"
fail=0
check() { if eval "$2"; then echo "pass: $1"; else echo "FAIL: $1 ($2)"; fail=1; fi; }
run() { # name scene args...
  local name=$1 scene=$2; shift 2
  CLIP_SCENE=$scene SETTLE=120 STILL_LEAVES=1 STILL_STDOUT="$work/$name.out" "$here/still.sh" "$work/$name.png" 486 1011 -- target/debug/denial-clip "$@"
  echo "$name: exit $? stdout: $(tr '\n' '|' <"$work/$name.out")"
}
probe() { ffprobe -v error "$@"; }
# The mean colour of a region of the frame shown at a time: "r g b". A
# file that does not name its colours is read as BT.709, as Clip reads it.
bt709=(-vf scale=in_color_matrix=bt709:flags=accurate_rnd+full_chroma_int)
colour() { # file seconds WxH+X+Y
  ffmpeg -v error -ss "$2" -i "$1" -frames:v 1 -f image2pipe -c:v png - | magick png:- -crop "$3" +repage -resize 1x1! -format '%[fx:int(255*r)] %[fx:int(255*g)] %[fx:int(255*b)]' info:
}
red() { read -r r g b <<<"$(colour "$@")"; [ "$r" -gt 150 ] && [ "$g" -lt 110 ]; }
# How unlike two files' frames are over a region, 0 to 1.
unlike() { # a ta b tb region
  ffmpeg -v error -ss "$2" -i "$1" -frames:v 1 "${bt709[@]}" "$work/a.png" -y; ffmpeg -v error -ss "$4" -i "$3" -frames:v 1 "${bt709[@]}" "$work/b.png" -y
  magick compare -metric MAE "$work/a.png[$5]" "$work/b.png[$5]" null: 2>&1 | sed 's/.*(\(.*\))/\1/'
}
more() { awk "BEGIN{exit !($1 > $2)}"; }

# ---- Done: a timed arrow (0:03 to 0:06), a redaction over the whole clip,
# a trim to 0:02..0:09, on a fresh recording: written over itself.
cp "$sample" "$work/Recording-20261217-120000.mp4"
fresh=$work/Recording-20261217-120000.mp4
run done redact+arrow+trim+done --fresh "$fresh"
check "Done prints saved <absolute path>, then redacted" '[ "$(cat "$work/done.out")" = "saved $(realpath "$fresh")
redacted" ]'
check "a fresh recording is written over, no sibling" '[ "$(ls "$work"/*.mp4 | wc -l)" = 1 ] && [ ! -e "$fresh.partial" ]'
check "H.264 at the recording's size" '[ "$(probe -select_streams v:0 -show_entries stream=codec_name,width,height -of csv=p=0 "$fresh")" = "h264,1216,2688" ]'
length=$(probe -show_entries format=duration -of csv=p=0 "$fresh")
check "the length is the trim's, 7 s (is $length)" 'more "$length" 6.95 && more 7.05 "$length"'
check "sound is kept" '[ "$(probe -select_streams a -show_entries stream=codec_name -of csv=p=0 "$fresh")" = aac ]'
# The arrow's shaft, half way: saved time = recording time - 2.
arrow=4x4+513+1368
for at in 0.5 0.9 4.2 6.5; do check "no arrow at saved 0:0$at" '! red "$fresh" '"$at $arrow"; done
for at in 1.3 2.5 3.8; do check "the arrow at saved 0:0$at" 'red "$fresh" '"$at $arrow"; done
# The redaction: its pixels differ from the recording's on every frame;
# beside it nothing changed.
for at in 0.1 1.7 3.4 5.1 6.8; do
  rec=$(awk "BEGIN{print $at + 2}")
  check "redacted at saved 0:0$at" 'more "$(unlike "$fresh" '"$at"' "$sample" '"$rec"' 500x110+80+625)" 0.004'
  check "untouched beside it at saved 0:0$at" 'more 0.004 "$(unlike "$fresh" '"$at"' "$sample" '"$rec"' 300x200+800+2300)"'
done

# ---- Done without --fresh, sound off, a trim alone: a stream copy beside it.
cp "$sample" "$work/Other.mp4"
run copy trim+sound-off+done "$work/Other.mp4"
copy=$work/Other-edited.mp4
check "without --fresh, Done writes <stem>-edited.mp4" '[ "$(cat "$work/copy.out")" = "saved $(realpath "$copy")" ] && cmp -s "$sample" "$work/Other.mp4"'
check "sound off: no sound track" '[ -z "$(probe -select_streams a -show_entries stream=codec_name -of csv=p=0 "$copy")" ]'
sizes() { probe -select_streams v:0 -show_entries packet=size -of csv=p=0 "$1" | tr '\n' ' '; }
check "a trim alone is a stream copy: its packets are a run of the recording's own" 'n=$(sizes "$copy" | wc -w); [ "$n" -ge 200 ] && case "$(sizes "$sample")" in *"$(sizes "$copy")"*) true;; *) false;; esac'
copied=$(probe -show_entries format=duration -of csv=p=0 "$copy")
check "the copy is 7 s long (is $copied)" 'more "$copied" 6.9 && more 7.1 "$copied"'

# ---- Share, GIF, Copy: <stem>.gif beside the video.
cp "$sample" "$work/Gif.mp4"
CLIP_SCENE=redact+arrow+trim+gif SETTLE=30 STILL_STDOUT="$work/gif.out" "$here/still.sh" "$work/gif.png" 486 1011 -- target/debug/denial-clip "$work/Gif.mp4"
gif=$work/Gif.gif
check "the GIF is <stem>.gif and is reported" '[ "$(cat "$work/gif.out")" = "saved $(realpath "$gif")" ]'
check "a GIF, 12 frames a second for 7 s, the longer side 720" '[ "$(probe -count_frames -show_entries stream=codec_name,height,nb_read_frames -of csv=p=0 "$gif")" = "gif,720,84" ]'
garrow=2x2+137+366
for at in 0.5 4.3 6.5; do check "GIF: no arrow at 0:0$at" '! red "$gif" '"$at $garrow"; done
for at in 1.4 2.5 3.7; do check "GIF: the arrow at 0:0$at" 'red "$gif" '"$at $garrow"; done
exit $fail
