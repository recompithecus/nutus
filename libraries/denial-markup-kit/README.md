# denial-markup-kit

The editor Denial's markup apps share: [Markup](../../apps/markup) for
screenshots and [Clip](../../apps/clip) for screen recordings.

- `doc`, `marks`, `style`, `text`, `font`, `geom`, `crop`, `redact`: the
  marks over a picture, how they are hit, reshaped and styled.
- `raster`: the marks drawn into pixels at the picture's own size. The
  canvas and the saved file both use it.
- `plan`: Markup's layout, one function of the window's size, and its
  parts, from which Clip builds its own.
- `view`: the picture's fit, zoom and pan.
- `drafts`, `save`, `apps`, `clipboard`, `cli`, `recent`: the stores and
  the shell's command line.
- `ui`: the editor's window parts (canvas, chrome, options, popovers,
  sheets, chips, text, crop, keys) as `Editor<H>`, and the recent files'
  grid.

An app is a `ui::Host`: its layout, how its file opens, and what Copy,
Save, Done and Share write. Every other hook has the screenshot's answer
as its default: items of its own in the chrome, sheets of its own, state
that is undone with the marks (`Doc::extra`), which marks show now, and a
moving picture under the marks.

The library depends on `denial-look` and `denial-look-gpui` and on no app.
