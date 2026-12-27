# Saving and sharing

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

## The clipboard

GPUI cannot put an image on the Wayland clipboard at the revision Denial
pins: its client offers only text MIME types and sends only text. And Markup
closes on Done, while a Wayland selection lives only as long as the client
offering it. So the image goes to `wl-copy --type image/png`
(the kit's `clipboard.rs`), which keeps offering it after Markup exits; without
`wl-copy` on `PATH`, Copy says "Copy failed". Markup replaces the clipboard's
contents; removing the unedited capture from the shell's clipboard history
is the shell's to do.

