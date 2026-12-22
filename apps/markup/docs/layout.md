# Layout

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

