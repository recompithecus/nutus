# Markup

Screenshot markup editor for Denial, written with GPUI: crop, pen, marker,
arrow, box, text and redaction (pixelate or blur) over a screenshot, then
Done saves it, puts it on the clipboard and closes. Denial's shell opens it
from its post-capture preview card; it also opens any PNG or JPEG.

It keeps to Denial's mobile materials (denial/docs/MOBILE_APP_MATERIALS.md):
the screenshot on the window's backing, the chrome in glass groups, popovers
as raised islands, Share and Discard as modal sheets from the bottom edge.
Only ✓ Done is filled with the accent.

## Layout

One function, `plan(w, h)` in `plan.rs` of `libraries/denial-markup-kit`, decides every layout from the
window's width and height in the app's units, and nothing else: not the
device, the orientation or the input. Below a 1:1 window the chrome is bars:
a top bar (Close, Crop, Undo and Redo, Copy and Share, Done), an options row
and the tool bar. From 1:1 it is rails beside the image: the tools and Crop,
the options, and the actions. Chrome takes at most a third of the axis it
lies on. When it does not fit, space yields first, then groups move whole
into More (Copy and Share, then Crop) or More tools (Marker, Redact, Box,
Text, Arrow; Pen never), and the options fold into a colour button and then
a Style popover. Below the floor one bar remains: Close, the tool, Style,
Undo and Redo, More, Done. Nothing is ever more than one tap away. While a
text is typed, the text group (Colour, Size, Label, End) takes the tool
bar's place and rides on the keyboard. Its `plan_tests.rs` holds the
mock-up's boundary tests, one unit either side of every threshold.

The image fits the canvas whole, a tall capture fits its width from the top,
and a small one is shown at most 4× its capture size, with square pixels.
It keeps 29 units from the window's sides, clear of Denial's Back strips.
The same 48-unit targets serve touch and pointer; only the hit floors on the
canvas differ (a handle 44 units by touch, 16 by pointer).

## Marks

Marks are kept in image pixels (the kit's `doc.rs`), sized in the capture's lp, so
a 4 lp pen looks 4 lp wide when the image is shown at its captured size. Pen,
Arrow, Box and plain Text have a halo so red reads on red; the marker is one
path at 40%, so it never darkens where it crosses itself. A tap never draws:
it selects a mark, whose options and handles then show; a second tap on a
text edits it in place. Text wraps at the image's right edge, a long word by
character. Hold a stroke still for 600 ms and it straightens; Shift draws
straight lines at 15° steps, square boxes and aspect-held crops.

Undo and Redo keep 500 steps, one per add, move, resize, style change,
delete, crop session or text session.

The canvas shows the document as the kit's `raster.rs` draws it at the image's own
pixel size, in tiles redrawn off the main thread where marks changed
(`ui/tiles.rs`). The saved file is drawn by the same code, so what is on
screen is what is saved. A redaction replaces the capture's real pixels,
cell averages or a Gaussian blur, before any mark is drawn: neither the
saved PNG nor the clipboard keeps the pixels under it.

## Find private info (auto-redact)

The Redact tool's options end with **Find** (in More as "Find private info"
where the row has no room). It reads the picture with `libraries/denial-ocr`
on the readers the user allows, This phone unless widened: the NPU through
npud, then the CPU through ONNX Runtime, one at a time, never past the
limit. Each email, phone number, card, IBAN, IP address, key or one-time code
found shows on the image as the redaction it will be, with a white edge; a
tap keeps one visible (dashed edge). The panel takes the bottom groups' place
(the tool rails' in landscape) and says who read it, and why when it fell
back: "Read by This phone (CPU): the NPU was busy." **Redact N** adds the
hidden ones as Redact marks in one undo step; Cancel, Back or Esc leave
nothing. When no reader worked: "Couldn't read the text", with the readers
tried. Names and street addresses are not found. When the panel's words need
more room, it grows over the canvas and the image refits above it. Debug
builds take `MARKUP_FIND=tool|more|read|keep|apply|undo` for stills.

## The automatic check

With Settings › Privacy › "Private details in images" on (all three by
default), Markup checks a picture for private details by itself, with
`libraries/denial-privacy`, the code `denial-redact` runs for the shell:
This phone (NPU) only, within 1 s, never the CPU; a busy NPU, a battery
under 15 % that is not charging, or a hot phone skip it.

- **On open**: "3 private details found · Review" at the canvas's bottom,
  nothing drawn or changed. Review opens Find's review with those finds (no
  second read). After 6 s the chip folds into a count on the Redact tool.
  Nothing found or skipped: nothing shows.
- **Share**: the sheet shows the picture with what it would hide, the kinds,
  Review in Markup, and **Share hidden** (chosen) / Share as is over Copy
  image and the apps. Share hidden writes the finds hidden; over a fresh
  capture it keeps the original 24 h, as the screenshot card's Hide. When
  it could not check: "Not checked for private details", why, and **Check
  now**, which may use the CPU.
- **A file hidden earlier** (within 24 h, by the card or Share): it opens as
  its kept original with a Redact mark over each hidden box, and "3 details
  hidden · Undo"; Undo puts the original back in the file.

The caution tone (Denial's `performanceWarning` amber, `Look::caution`)
marks only what is exposed now: the check's title, Share hidden, the chip's
shield and Review, all from `ui/caution.rs`. Debug builds take
`MARKUP_AUTO=found|later|review|share|share-failed` for stills.

## Done, Copy, Share, Back

- **Done** writes a fresh capture (`--fresh`) over itself; any other file
  gets the first free sibling `<stem>-edited.png` (`-edited-2`, …). It writes
  `<name>.png.partial` and renames it. Then it copies the image and closes.
  With no marks and no crop it closes and writes nothing. A failed save keeps
  the window open with a chip and shakes ✓.
- **Copy** puts the edited image on the clipboard and writes nothing.
- **Share** is Markup's own sheet: Copy image, then every app whose
  `.desktop` file declares `image/png` or `image/*` in the XDG application
  folders, the last one used first, then by name. A tap saves and starts the
  app on the file.
- **Back** and Escape close and keep the marks as a draft in
  `~/.local/state/denial-markup/drafts/<sha1(path)>.json`, never the pixels,
  for 7 days; opening the same file again brings them back. Only × asks
  before it discards.

Opened with no file, Markup shows the screenshots in `~/Pictures/Screenshots`
(or `$DENIAL_SCREENSHOT_DIR`) as a grid by day, newest first.

## The shell's contract

```
denial-markup [--share] [--fresh] [--scale S] [--from X,Y,W,H] [PATH]
```

| Option | Meaning |
|---|---|
| `--fresh` | The capture is new and may be overwritten. |
| `--scale S` | The capture's output scale: image pixels per lp. Mark sizes are in capture lp. |
| `--from X,Y,W,H` | The thumbnail's rectangle in screen lp: the image grows from it into place. Used only where the window covers the screen (a phone); elsewhere a window cannot know where it is, so it is ignored. |
| `--share` | Opens straight into the Share sheet. |

On Done with a saved result Markup prints `saved <absolute path>` on stdout,
then `redacted` on a second line if the result holds a redaction, and exits
with 0. Closed without saving, it prints nothing and exits with 0.

## The clipboard

GPUI cannot put an image on the Wayland clipboard at the revision Denial
pins: its client offers only text MIME types and sends only text. And Markup
closes on Done, while a Wayland selection lives only as long as the client
offering it. So the image goes to `wl-copy --type image/png`
(the kit's `clipboard.rs`), which keeps offering it after Markup exits; without
`wl-copy` on `PATH`, Copy says "Copy failed". Markup replaces the clipboard's
contents; removing the unedited capture from the shell's clipboard history
is the shell's to do.

## Keys

| Key | Action |
|---|---|
| P M A R T B C | Pen, Marker, Arrow, Box, Text, Redact, Crop |
| 1–6 | Red, Yellow, Green, Blue, White, Black |
| [ ] | Width, size or strength down, up |
| X | Pixelate/Blur, Outline/Filled, Label/Plain |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | Undo, redo |
| Ctrl+C, Ctrl+S, Ctrl+Enter | Copy, save and stay, Done |
| Enter | Crop: leave it; a selected text: edit it |
| Delete, Backspace | Delete the selected mark |
| Esc | Back: the drag, the text, a sheet, a popover, crop's changes, the selection, then close with a draft |
| Ctrl+0, Ctrl+1, Ctrl+=, Ctrl+− | Fit, 100%, zoom in, out |
| Wheel, Shift+wheel, Ctrl+wheel | Pan, pan sideways, zoom at the pointer |
| Space+drag, middle drag | Pan |
| Arrows, Shift+arrows | Nudge the selection 1 or 10 px |

Double tap on empty canvas zooms to 2.5× around the tap and back; a touchpad
pinch zooms too. On a touchscreen, two fingers pan and pinch where the GPUI
recognises them: the image point under the fingers stays under them, even
at the fit, and when they lift the view settles, back to the fit when zoomed
out past it, else back inside the canvas. A second finger that lands just
after a stroke began takes that stroke back. The GPUI Denial pins has no
touch pinch, and while the first finger draws (a touch drag the canvas
claims) it drops every other touch, so there the app never learns of the
second finger.

## Icon

`org.denialwm.Markup.png` is Yaru's `screenshot-app` from
`icons/src/fullcolor/default/apps/` (commit `7f18973e`), CC BY-SA 4.0, made
as the other apps' icons are: the 256-unit drawing of its source sheet, the
viewBox cropped to the drawing, rendered at 512 px with `rsvg-convert`.

## Dependencies

- `libraries/denial-look`, `libraries/denial-look-gpui` and `libraries/denial-markup-kit`: the editor itself, which Clip shares.
- The local `../gpui` checkout, as in Messages (see its README).
- At run time, `wl-copy` from wl-clipboard for the clipboard, and a font for
  text marks: the user's, else Noto Sans, Adwaita Sans, Inter, Cantarell or
  DejaVu Sans, at semibold, found through fontconfig.

## Build

On the host, `cargo run --release -- PATH` from this directory.

For the phones, Phonewave's `denial-apps` recipe packages the apps; Markup
is not in it yet. It would install `denial-markup`, its `.desktop` file and
icon as the recipe does for the others, and depend on `wl-clipboard`.

Both write to `target/` at the denial-apps root. `cargo test -p markup -p denial-markup-kit`
runs the plan's boundaries and the pure parts: marks, redaction, crop, text
layout, saving, drafts, the Share list and the command line.
