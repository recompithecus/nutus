# Icons a theme may bring: the list and the files both readers share

The same folder is in Denial's shell (`packages/denial_flutter_sdk/theme_icons`) and in the apps
(`libraries/denial-look/theme_icons`). Change it in both or in neither: `SHA256SUMS` is checked by a
test on each side, and `diff -r` of the two folders must say nothing.

- `meanings.json`: every name a theme may draw, what it says to the reader in plain words, which
  reader uses it, and whether it needs a second drawing, `<name>.on.svg`, for on.
- `good/`: files that must be read, each with a `.txt` of what must be read from it: a line a
  shape, `s` stroked, `f` filled, `-` neither, its opacity, its path. Numbers have at most 4 decimals.
- `bad/`: files that must be refused.
- `blank/`: files that are read and cannot be seen, at any stroke a theme may give: they leave no ink on
  the grid, or none from a part whose opacity is 0.4 or more. The icon counts as missing. Every file
  in `good/` can be seen.

A drawing has at most 1024 pieces: a line or a curve each, also where one letter is followed by many,
and each move and close. A circle is four.

A family has at most 1000 files named `*.svg`, and one with more is left out whole. Other files beside
them count for nothing and change nothing. Only the walk itself ends, at 10000 entries of
any kind: a folder with more is left out whole too, for it is listed in no fixed order.
