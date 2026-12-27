# Marks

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

