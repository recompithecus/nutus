# Clip

Screen recording editor for Denial, written with GPUI: trim the start and
the end, crop the picture, pen, marker, arrow, box, text and redaction over
it, each for the whole clip or for a part of it, sound on or off. Done saves
the video, puts the file on the clipboard and closes. It is the video
sibling of [Markup](../markup) and is built on the same editor,
`libraries/denial-markup-kit`. Denial's shell opens it from the card that
follows a recording; it also opens any MP4.

It keeps to Denial's mobile materials, as Markup does. Only ✓ Done is
filled with the accent.

## Layout

One function, `plan(w, h)` in `src/plan.rs`, decides every layout from the
window's width and height in the app's units and two flags (a text is being
typed; the one bar shows the timeline), and nothing else. It is Markup's
layout with one more group, the timeline: Play, one track and a time
readout.

- Below a 1:1 window the chrome is bars: the top bar (Close, Crop, Undo and
  Redo, Sound and Share, Done), the timeline, the options row and the tool
  bar. The timeline's row outlives the options row: where four rows are
  over a third of the height, the options fold behind Style.
- From 1:1 it is rails beside the picture, and the timeline is a bar under
  the canvas between them.
- Where neither fits, one bar remains. A wide one holds the track inline; a
  narrow one has a Timeline button that swaps the bar for Play and the
  track; last, Timeline is a row in More.
- The readout is information: it is inline only while the track's lane
  keeps 144 units, else a chip over the track while a finger is on it.

Nothing is ever more than one tap away. `src/plan_tests.rs` holds the
mock-up's boundary tests, one unit either side of every threshold, and the
sizes of the brief's ladder.

An app's unit is 0.9 lp of its window (`denial_look::APP_ZOOM`). On a phone
whose 608 lp wide screen has App size 1.25, the window is 486 lp wide: 540
units, and 540 × 1123 for the layout once the status strip and the gesture
zone are off.

## The timeline

The track is the whole recording from end to end at every width, so the
same motion means the same share of it. On it: the kept span with a handle
at each end, the playhead, and a thin bar in its ink for each mark that
shows for a part of the clip, in up to three rows.

The two handles belong to the timeline's subject. With nothing selected
they are the trim. With a mark selected they are that mark's time range, in
the mark's ink, and the readout says the range. A handle has a 48-unit
target, 28 outward and 20 inward; a press elsewhere on the track moves the
playhead. The clip keeps at least 0.5 s.

A new mark shows for the whole clip. To limit it, select it and drag the
range's handles, or use **Shows** in the options: Whole clip, From here,
Until here ("here" is the playhead). A mark outside its range is not on the
canvas and cannot be tapped; the selected one stays as a ghost at 35 %.

Marks do not follow a thing that moves. Cover its whole path, or use one
box for each place it rests in, each limited to its seconds.

## What plays is what is saved

`src/compose.rs` has one function, `compose`, that gives the clip's picture
at a time: the recording's frame, the redactions in its pixels, the marks
that show then, drawn by the code that draws Markup's. Playback, scrubbing
and the saved file all call it. While the picture rests on a frame, the
editor shows that frame at its own size with the marks over it, as Markup
shows a screenshot, by the same drawing code.

In the playing and the saved clip a timed mark ramps in and out over 0.1 s;
a redaction and a filled box cut hard, so no frame of their range is partly
covered. While paused, a mark that shows is whole.

## Media

Clip runs `ffmpeg` and `ffprobe` as programs and passes frames through
pipes (`src/media`). It links no media library.

- **Open:** `ffprobe` gives the size, the sound track and every frame's
  time. A screen recorder may leave out frames in which nothing moved, so
  the frames' own times are the timeline; nothing assumes a constant rate.
  An ordinary MP4, a fragmented one (a recorder that was killed) and one
  with no sound all open.
- **Play and scrub:** one `ffmpeg` writes raw frames from the playhead on;
  a seek starts another. While playing, frames are decoded with the longer
  side at most 1344 px and frames that are late are skipped. The sound
  plays through `ffmpeg`'s PulseAudio output where there is one.
- **Save, trim or sound only:** `ffmpeg -c copy`. Nothing is encoded, so it
  is done at once. The copy starts at the keyframe at or before the trim's
  start and marks the earlier frames as not shown (an edit list), as
  `ffmpeg` does.
- **Save with marks or a crop:** each frame is composed and piped to
  `ffmpeg` as raw RGBA in a Matroska stream, which carries each frame's own
  time; it is encoded with libx264 (CRF 18, `veryfast`, yuv420p, BT.709)
  and the sound of the kept span is copied beside it.
- **GIF:** 12 frames a second, the longer side at most 720 px, a palette
  made from the clip.

A file is written as `<name>.partial` and renamed.

Measured on a desk (Ryzen 5 7600X) for the 14 s, 1216 × 2688 sample: the
copy 0.03 s, a save with marks 9 to 12 s at low priority beside other
builds (`ffmpeg` alone decodes and encodes it in about 6 s), the GIF 1.3 s,
a seek to one frame 0.10 to 0.16 s. The phone's speed is not measured. A hardware encoder
(`h264_v4l2m2m`) would be one argument; Clip does not depend on one.

## Done, Share, Back

- **Done** saves a video, with the sound as the switch says, puts the file
  on the clipboard as `text/uri-list`, and closes. A fresh recording
  (`--fresh`) is written over; any other file gets the first free sibling
  `<stem>-edited.mp4`. With nothing changed it closes and writes nothing.
- A save that encodes shows a sheet after 400 ms: "Saving video" or "Making
  GIF", a bar that fills with the frames written, the time left, Cancel.
  Cancel, Back and Esc write nothing; a chip says "Not saved". A failed
  save keeps the window open with a chip and shakes ✓.
- **Share** is Clip's own sheet: Video or GIF, a line that says what you
  get (length, sound, an estimated size, "Saves at once." or "Takes about
  7 s."), Copy video or Copy GIF, then every app whose `.desktop` file
  declares `video/mp4` or `image/gif`. A GIF is written as `<stem>.gif`
  beside the video. Share never writes over the recording.
- **Sound** in the top bar keeps or drops the recording's sound track: off
  mutes the preview and the saved file has no track. One undo step.
- **Back** and Escape close and keep the edits (marks, crop, trim, sound,
  never pixels) as a draft in
  `~/.local/state/denial-clip/drafts/<sha1(path)>.json` for 7 days. Only ×
  asks before it discards.

Opened with no file, Clip shows the recordings folder as a grid by day,
each with its first frame and its length.

## The shell's contract

```
denial-clip [--share] [--fresh] [--scale S] [--from X,Y,W,H] [PATH]
```

| Option | Meaning |
|---|---|
| `--fresh` | A new recording the user has not seen saved: Done writes over PATH. Without it, Done writes `<stem>-edited.mp4` beside it. |
| `--scale S` | The recording's pixels per lp. Mark sizes are in lp. Without it, 2 where the shorter side is 1000 px or more, else 1. |
| `--from X,Y,W,H` | The thumbnail's rectangle in screen lp: the picture grows from it into place. Used only where the window covers the screen. |
| `--share` | Opens with the Share sheet up. |
| no PATH | The recent recordings. |

- On Done with a saved result Clip prints `saved <absolute path>` on
  stdout, then `redacted` on a second line if a redaction was applied.
- On Share to GIF it writes `<stem>.gif` beside the video and prints
  `saved <absolute gif path>`.
- The exit code is 0 on Done, Back and Discard, and not 0 only on a crash.
  A bad option exits with 2 before any window opens.
- The recordings folder is `$XDG_VIDEOS_DIR/Screen recordings/`, else
  `~/Videos/Screen recordings/`. Clip opens any MP4 with H.264, whatever
  its name, size or orientation, with or without sound, at a constant or a
  variable frame rate, ordinary or fragmented.

## Keys

Markup's keys hold. Added:

| Key | Action |
|---|---|
| Space | Play or pause (held with a drag: pan) |
| ← →, with Shift | One frame, one second, when no mark is selected |
| Home, End | To the trim's start, end |
| I, O | The start, the end, of the selected mark's range or of the trim, goes to the playhead |
| S | Sound on or off |
| Ctrl+C, Ctrl+S, Ctrl+Enter | Save and copy the file, save and stay, Done |

## What version 1 does not do

Marks that follow a moving thing, a zoomed track, the microphone. A trim
without marks begins on the frame asked for only in players that honour
edit lists (`ffmpeg`, mpv, browsers do).

## Icon

`org.denialwm.Clip.png` is Yaru's `mediaplayer-app` from
`icons/src/fullcolor/default/apps/` (commit `7f18973e`), CC BY-SA 4.0, made
as the other apps' icons are.

## Dependencies

- `libraries/denial-look`, `libraries/denial-look-gpui` and
  `libraries/denial-markup-kit`.
- The local `../gpui` checkout, as in Messages. Two-finger pan and pinch on
  a touchscreen need the GPUI that has them, as for Markup.
- At run time: `ffmpeg` and `ffprobe` (with libx264 and AAC; the `pulse`
  output for sound while playing), `wl-copy` from wl-clipboard, and a font
  for text marks, as Markup.

## Build and test

On the host, `cargo run --release -p clip -- PATH`. `package.nix` is for
`pkgs.callPackage`: it installs `denial-clip`, the `.desktop` file
(`MimeType=video/mp4;`) and the icon, and wraps the program so it finds
`ffmpeg`, `ffprobe` and `wl-copy`.

`cargo test -p clip -p denial-markup-kit` runs the plan's boundaries, the
timeline, the model, the composed picture, and real saves of generated
recordings read back by frames (they need `ffmpeg` and `ffprobe` on `PATH`,
and pass with a note where there are none).

`tools/headless/clip.sh` takes stills of a debug build with no screen, and
`tools/headless/clip-export.sh` runs Done and Share to GIF through the
window and reads the written files back.
