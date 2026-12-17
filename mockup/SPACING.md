# asama process manager — spacing, radius and alignment (round 4, PROTOTYPE)

Every gap, inset, padding and corner in the mock-up comes from this file. The
numbers are denial-look's (`libraries/denial-look/src/lib.rs`,
`denial-look-gpui`, `apps/packages/src/packages/parts.rs`, `apps/settings`,
`apps/sensors`, `apps/messages`). The measurement is a script, not an eye:
`spacing-measure.js` (run by `spacing-measure.sh before|after`, report by
`spacing-report.py`). `?guides=1` draws the same geometry on the live page.

## 1. Units and tolerance

- All numbers are app units: 1 unit = 0.9 lp (`APP_ZOOM`). The script divides
  `getBoundingClientRect` by the app's zoom (drawn width ÷ its width in units).
- Tolerance 0.5 unit for boxes. Where a glyph's place inside its line box
  decides the result (text centred in a button, an icon centred on a glyph,
  a tile's letter), the tolerance is one CSS pixel (1.1 to 1.4 units): Chrome
  rounds font ascent and descent to whole CSS pixels at each size, which no
  CSS value controls. Every line box itself is checked at 0.5.
- An island's height may be off a whole unit by 0.1 + 0.01 per box in it:
  Chrome lays out in 1/64 CSS px, and at zoom 0.9 a 3-unit inset is 2.7 px,
  stored as 2.6875. Every child height was checked to be whole.

## 2. The spacing scale

One scale, nine steps. Each step is a token in the baseline.

| Step | Token (source) | Used for |
|---|---|---|
| 2 | `group_label` pb 2; tab label gap 2; `HANDLE_GAP` (Settings) | label to its rows; tab icon to word; the line between name and second line; share-bar parts |
| 4 | top group row px 4 (Packages `chrome.rs`); `GROUP_PAD` | controls in the phone top group; a part and what names it (caption → reading, line → its ends, cluster → cluster); card rows from the card edge |
| 6 | `INSET` (lib.rs) | window gutter; a control inside an island or group (measure switch, desk group controls, menu items); `PILL_TOP` 6 |
| 8 | `CARD_INSET` (Settings) | sheet panels from the sheet and from each other; gaps in a button row and in a group; meter track to value; meters to the switch |
| 10 | `ISLAND_GAP` (mobile) | island to island; top group to content; a 60 row's tile margin ((60 − 40) / 2) |
| 12 | `ROW_PAD` = `ROW_GAP` = `CONTENT_EDGE` (parts.rs, mobile) | row insides, island content box, pane side edge, Phone island meters, table columns, gap between parts of a graph |
| 16 | `PAD` (Sensors) | graph islands on every side; Tune; desk card text edge; heading above a Tune group |
| 24 | Packages notice pt 24; G:295 search → actions | the desk search group to the actions group; the bottom of Tune's body |
| 32 | 2 × PAD | the desk empty state's top and bottom |

Derived positions (not steps, each is a sum of steps and sizes and is checked as
an alignment): the text edge `ROW_TEXT` = 12 + tile + 12 = 64 / 56 / 46 for a
40 / 32 / 22 tile; a pane's top = top group bottom + 10; a sheet's text edge =
8 + 12 = 20; the footer detail's text edge = 16 + 18 icon + 12 = 46.

### Component insides kept from the baseline (justified exceptions)

The script lists each one it meets (`justified exceptions` in the report).

| Component | Numbers | Source |
|---|---|---|
| chip | px 11, py 3, gap 6 | `denial-look-gpui` `chip()` |
| trailing note (`/` hint, key caps) | px 9, py 3, round | Packages `trailing()` |
| field | px 11 | Packages `chrome.rs` search field |
| button with a label | px 18 | Packages `button()` |
| segmented control | track pad 3, gap 3, marker radius 9 | Settings `SEGMENT_GAP` 3, nested(12, 3) |
| island label | px 14 (ROW_PAD + 2), pt 12, pb 2 | Packages `group_label` |
| notice (empty state) | px 21, pt 24, pb 20, gap 9; action 7 more (= 16) | Packages `notice()` |
| dialog (confirm, Polkit) | px 20, pt 21, pb 16, gap 7; buttons pt 9, gap 6, at the trailing edge | Messages `dialog()` |
| bottom sheet | pb 41.1 | `GESTURE_INSET` 37 / 0.9 |
| keyboard, quick tile, dashboard card radius 24 | not restyled | the shell's own surfaces |

## 3. The radius set

| Radius | Formula (lib.rs) | Where |
|---|---|---|
| 18 | `group_radius` = max(nested(24, 6), 0.7 × 24) | islands, glass groups, sheets, menus, Tune |
| 12 | `control_radius` = nested(18, `INSET` 6) | buttons, fields, segmented tracks, desk group controls (6 in from an 18 group), row focus is 10 |
| 10 | nested(18, `CARD_INSET` 8) = Settings `panel` | sheet panels; the share fill's box (nested(18, 10) = 9.9) |
| 9 | nested(12, 3) | segment marker in a 12 track |
| 3 | `MIN_RADIUS` | table header cells (focus ring only) |
| 0.24 × side | Packages `tile` | every tile, app or service (40 → 9.6, 32 → 7.7, 22 → 5.3) |
| full round | chip rule | chips, trailing notes, tab pill, meter track, share bar, grab handle |

## 4. Line boxes and the row

Every line box is a whole number: 12 text → 16, 13 → 18 (16 beside a 15 label),
14 → 20, 15 → 20, 16 → 20, 17 → 22, 20 → 24, 26 → 32.

| Row | Height | Tile and its margin | Text block | Value |
|---|---|---|---|---|
| Phone list | 60 (Tune) | 40, 10 above and below | name 20 + 2 + second 18 = 40: name top = tile top, second bottom = tile bottom | in the name's line box (same top, same 20 box, same baseline), ends at 12 from the edge; width fixed per measure (60 for %, 72 for GB: `<0.1%` is 58, `12.4 GB` is 70) so every value ends and every meter starts on one x |
| Touch table | 48 | 32, 8 | one line, or 40 centred (two lines) | cells in the name's line box; a 14 cell beside a 16 name moves 0.7 down (0.346 × 2, DejaVu metrics) so both share a baseline |
| Desk table | 30 (Tune) | 22, 4 | one line 20 | cells in the same 20 box |
| Card row | 44 | 28, 8 | one line | value at the card's PAD 16 |

Alignment lines (drawn by `?guides=1`): tile edge 12; text edge (the
hairline starts there); value edge (W − 12); meter start. The island label
starts at 14, its total ends on the value edge. A table's label row puts each
subtotal on its column's edges, and its name on the text edge, as the header.

## 5. The share mark

Rounds 1–3 filled each row from its leading edge at full height: adjacent fills
touched and made a staircase. The quick "capsule" that replaced it sat at left 6
(the tile is at 12), 4 from the row (the tile's margin is 10), radius 12 with no
relation to its 4 inset, and small shares made a blob half behind the tile.
Measured and rebuilt as three forms (Tune "Share mark", `?mark=meter|fill|none`):

| Form | Geometry (measured) | Encodes | Cost |
|---|---|---|---|
| **Meter by the value** (default) | track 48 × 4, round ends, control fill; level in accent; centred on the value's line box (checked: 0); ends 8 before the value column; every track starts on one x down an island (checked: 0). Table: ends the name cell, yields under 256 of cell (name 200 + 56) | the row's share of the phone, on one fixed scale for every row | quiet: the brief's one bold mark becomes a calm one; shares under 2% draw an empty track; 56 units come off the name on line 1 (the second line runs under it) |
| Row content fills | the content box: from the tile's edge (12) to the value edge (W − 12), the tile's top and bottom (10 / 50 in a 60 row), radius 10 = nested(18, 10); filled from under the tile with a straight level; a share adds the box past the tile, and none shows under ROW_GAP 12 of it | the same share, as the brief's poured row | the level edge crosses the second line's words; text sits 4 from the fill's top edge; a 0.4 corner difference to the tile (9.6) hides under the tile |
| Value only, one bar | no row mark; one 8 × full-width bar in the Phone island, between the meters and the switch: each open app a part in its own tile colour, the rest in foreground 0.35, gaps 2 | how the phone's load splits, once | uses the avatar colours as data (the tiles are the key); no bar on the desk table; a part under 4 units joins the rest |

Recommendation: **Meter by the value** (opinion). It is the only form where
every row carries the same object at the same x with the same scale, so the
eye compares down the list without reading; it never puts a shape behind text;
it has no small-share edge case (an empty track is the true reading). The
content-box fill is the closest to the approved direction and now aligns
exactly, but its level edge still cuts through words. Simon should compare
`shots/spacing/share-compare-portrait.png` and `share-compare-desk.png` on
the phone.

## 6. Surfaces

| Surface | Spec |
|---|---|
| Phone top group | `INSET` 6 from the window, 56 high, row px 4 gap 8; title at 14; 48 buttons 4 from the edges; edge drawn as an inset 0.5 shadow (a 0.5 border snapped to a device pixel and pushed every child 1.1) |
| Desk groups | 56 high; every control 44 so it sits 6 from all four edges; marker and controls radius 12; search field unfilled, px 11, so the glyph is 17 from the edge both ways; search → actions 24 |
| Phone island | meters 12 from top and sides (caption on the tile edge, value on the value edge), caption and value on one baseline; switch 8 below, 6 from the island's sides and bottom |
| Sections | island label 12 + 20 + 2 = 34; rows 60; hairline from the text edge to the island edge |
| Tab bar | 52 + 41.1; pill 56 × 28 at 6 |
| Bottom sheet | body px 8; head tile at 12; panels at 8, 8 apart; panel text at 20; facts' icons at 20; process rows 48 |
| Side sheet | as the bottom sheet; the action is pinned to the foot (sticky) so it stays on the surface when the body scrolls; desk buttons 36 |
| Confirm, Polkit | Messages `dialog()` (section 2) |
| Menus, long-press group | pad 6, items 48 (36 on a desk) at px 12, gap 12; a note or tick ends 12 from the item edge |
| Graphs | PAD 16 on every side; parts 12 apart; a part and its name 4 |
| Tune | PAD 16 from every edge; headings 16 above, 8 below; buttons 48 on touch, 36 on a desk |
| Desk card | text edge 16; rows 4 from the edge so the tile is at 16; values end at 16 |
| Desk footer | px 12, notes 6 apart; note px 16, controls 4 from the edge |

## 7. Measured defects, before → after

Same script on both trees (`site/_r3d/` = before, `site/` = after), 23 views.

| | Before | After |
|---|---|---|
| Off-scale or negative values (unique) | 61 | 0 |
| Misaligned checks (unique) | 58 | 0 |
| Per view, summed | 261 off-scale, 180 misaligned | 0, 0 |
| Justified exceptions | — | 43 values from 14 rules (section 2) |

Every unique defect found, with its fix:

| Defect (before) | Fix |
|---|---|
| Value 9.7 below the name's baseline in every list row (centred in the row) | value in the name's line box |
| Text block 39.35 high (lh 1.3 / 1.35, gap 1): name and second line on no tile edge | 20 + 2 + 18 = 40 = the tile |
| Share capsule at 6 / 4 / 12, staircase before that | section 5 |
| 0.5 borders snapped to 1 device px: top group title 15.1 (want 14), last button 1.1 off, menus 7.1 (want 6), tab pill 7.1 (want 6), desk groups ±1 | edges drawn as inset shadows |
| Desk nav group pad 7, segments 42, radius 11, seg px 18 | pad 6, 44, radius 12, px 16 |
| Desk search group pad-left 15, gap to actions 27, `/` hint margin 9 radius 6 | group 6 + field 11; gap 24; trailing note |
| Confirm at 16 / 12, full-width buttons 10 apart, 16 above title | Messages dialog 20 / 21 / 16, buttons at the end, 6 apart |
| Sheet facts' icons at 12 (panel text at 20) | facts px 12 |
| Phone island meters at 16 (tiles and values at 12), caption 1.7 off the value's baseline | 12; one baseline |
| Graph negative margins (−4, −6) and fractional line heights | gap 4 + 8 before a new part; whole line boxes |
| Table header margin −4, chip row margin −4, tree `+N` margin −4 | removed; `+N` in a fixed 22 box |
| Table header radius 6 | 3 (`MIN_RADIUS`) |
| Tiles 9.6 / 6.6 by min(12, 0.3 × side) for services | 0.24 × side for every tile |
| Island heights fractional (label line box 17.5) | label 20, its total 16 on the same baseline |
| Hairline 9.8 left of the name in deep tree rows | `+N` box counted in the hairline start |
| Tune at 13.1 / 29.1 (want 16), gaps 18 and 13, buttons 40, label wrapped in a button | PAD 16, gaps 8 / 16, 48 / 36, short labels |
| Desk card rows at 10 (card at 16) | rows at 4 + 12 |
| Measure menu button 42 and keyboard measure 36 without a 48 hit area | 48 hit area; keyboard options 48 |
| Caret margins 1, quick-tile hint margin 14 | 0; 16 |

## 8. Open

- The phone's own browser rounds fonts at its own scale; glyph offsets under
  one CSS pixel may differ there from zao's headless Chromium.
- The desk table's fill form spans every column (the content box is the row);
  a fill limited to the name cell was not built.
- Gestures and lift scale were checked by one swipe and one long-press in
  headless Chromium, not on the phone.
