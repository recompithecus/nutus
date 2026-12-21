# Build

On the host, `cargo run --release -- PATH` from `apps/markup`.

For the phones, Phonewave's `denial-apps` recipe packages the apps; Markup
is not in it yet. It would install `denial-markup`, its `.desktop` file and
icon as the recipe does for the others, and depend on `wl-clipboard`.

Both write to `target/` at the denial-apps root. `cargo test -p markup -p denial-markup-kit`
runs the plan's boundaries and the pure parts: marks, redaction, crop, text
layout, saving, drafts, the Share list and the command line.
## Dependencies

- `libraries/denial-look`, `libraries/denial-look-gpui` and `libraries/denial-markup-kit`: the editor itself, which Clip shares.
- The local `../gpui` checkout, as in Messages (see its README).
- At run time, `wl-copy` from wl-clipboard for the clipboard, and a font for
  text marks: the user's, else Noto Sans, Adwaita Sans, Inter, Cantarell or
  DejaVu Sans, at semibold, found through fontconfig.

## Icon

`org.denialwm.Markup.png` is Yaru's `screenshot-app` from
`icons/src/fullcolor/default/apps/` (commit `7f18973e`), CC BY-SA 4.0, made
as the other apps' icons are: the 256-unit drawing of its source sheet, the
viewBox cropped to the drawing, rendered at 512 px with `rsvg-convert`.

