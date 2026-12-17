# Tasks app — visual audit against the mock-up and the sibling apps

Date: 2026-12-17. App: `apps/tasks` on `local/task-manager` at `3aae8ab` ("before"). Spec: `site/` round 6 (`style.css`, `sheets.css`, `desk.css`, the `*.js` that build each part) and `shots/skill/after-*.png`.

Mode: product mode (frontend-design). The baseline is denial-look, denial-look-gpui and the sibling apps. No new look.

## How it was measured

- Before shots: `shots/app-fix/before/*.png`, taken on aka from the unchanged build with `~/.cache/tm-ui/shot2` (headless Sway, output scale 2.5). One app unit is 2.25 px, the same as the mock-up's 2x shots (`shots/skill/after-*.png`), so crops compare pixel for pixel. Portrait 1216×2688 px = 608×1344 lp, landscape 2688×1216, desk 2880×1800 = 1440×900 lp.
- The earlier shots in `shots/app/` were 486-px renders enlarged 1.25 times, and aka had no DejaVu Sans Bold, so every bold text was drawn regular. `shot2` adds the phone's Bold file (`site/fonts/DejaVuSans-Bold.ttf`) through `XDG_DATA_HOME`.
- Sources are named as `M:` mock-up file and selector, `L:` denial-look / denial-look-gpui, `P:` Packages, `S:` Settings, `C:` Calls, `Me:` Messages, `Se:` Sensors. Paths are under `apps/` or `libraries/` of denial-apps `364d2bf`.
- Markup ("newest app") is not in denial-apps `364d2bf` (`git ls-tree upstream/main apps/` has eight apps). Its direction file was not needed for a value; not read.

Status: **fixed** / **kept** (with the reason) / **left** (not done, see the end).

## A. Whole app

| # | Defect (before) | Evidence | Should follow | Status |
|---|---|---|---|---|
| A1 | Root text is 15 with line height 1.3. Segments, menu items, facts, the confirm text and the Tune rows all read one size smaller than the mock-up ("Memory" segment label: 135 px wide against 145 px) | `before/portrait-apps.png` against `skill/after-asama-portrait.png`, crop y 320–410 | M: `style.css` `.app { font-size: 16px }`, `:root { line-height: 20px }`; P: `packages.rs:1085` sets no text size (GPUI's 16) | **fixed** `app.rs` root 16 / 20; `parts.rs` `line()` |
| A2 | Figures are not asked to be tabular | code: `app.rs` root font | M: `style.css` `:root { font-variant-numeric: tabular-nums }`; frontend-design "numbers use tabular figures" | **fixed** `app.rs` `figures()` asks for `tnum` (DejaVu's figures are already of one width) |
| A3 | The list's last line ("555 processes, 2789 threads, load …") shows on the phone list, and its glyph tops are drawn over the tab bar's gesture zone at the window's bottom edge | `before/portrait-apps.png` y 2680–2689; `before/portrait-empty.png`, `portrait-one.png` | M: `apps.js` `skeleton()`: the footer exists only with the table; `style.css` `.footer { padding-left: var(--name-x) }` | **fixed** `rows.rs` `Row::Footer`: table only, on the names' edge. The text over the bar was a second defect, R1 |
| A4 | Red is used for the swipe "Close" button and the inline "Force close" | `gestures.rs` `swipe()` (`palette::DESTRUCTIVE`) | L: `denial-look/src/lib.rs:112` "Fill of a confirm button for something that cannot be undone, and of the end-call button. Nothing else is red."; M: `.row .swipe-close { background: var(--accent) }`, `.row .inline-force { background: var(--control) }` | **fixed** `gestures.rs` `swipe` (accent), `rows.rs` inline button (control fill) |

## B. Top group (Calls' search bar and round menu)

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| B1 | Search glyph 20 at 14 from the edge; the mock-up and Calls use 22 at 16, end pad 16 (4 with Close) | crop x 0–620, y 80–210 of both portrait shots | C: `calls/contacts.rs:252` `search_bar` (`pl 16`, `gap 10`, `ICON` 22, `end_pad`); M: `.tgroup.search` | **fixed** `chrome.rs` `top_bar` |
| B2 | Clear button 34 with an 18 glyph | `chrome.rs` `top_bar` | C: `calls/parts.rs:127` `button` (`TOUCH` 48, `ICON` 22); M: `.ibtn` 48 | **fixed** `parts.rs` `icon_button` |
| B3 | Menu glyph 23 | `chrome.rs` `more_button` | C: `ICON` 22, `round_group` (button = diameter − 8) | **fixed** |

## C. Phone island: meters and measure

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| C1 | Island is 86 units high, the mock-up's is 90: meters row is 26 high in a 6 pad; the mock-up's is 42 with pad 12 / 12 / 8 | crops y 225–435 | M: `.phone-island .meters { padding: 12px var(--row-pad) 8px; height: 42px }`, `.measure { padding: 0 6px 6px }` | **fixed** `chrome.rs` `summary`; crop `crops/phone-island.png` |
| C2 | Memory shows a bar; CPU and GPU show lines. The mock-up draws three lines | same crop | M: `apps.js` `drawPhoneIsland` (`hist.mem`) | **fixed** `model.rs` keeps a memory history |
| C3 | Captions in secondary; values 16; gaps 12 / 5 | same crop | M: `.meter .cap { color: var(--caption) }` (secondary 35% toward the accent, `look.js`), `.meter .val { font-size: 15px; min-width: 40px; text-align: right }`, `.meter { gap: 6px }`, `.meters { gap: 16px }` | **fixed** `chrome.rs` `meters`; caption and value on one baseline (`parts.rs` `on_baseline`) |
| C4 | Lines 1.7 wide with a 0.32 fill | `charts.rs` `spark` | M: `.spark .ln { stroke-width: 1.5 }`, gradient .35 → 0 (`ui.js` `gradient`); graphs keep 2 and .32 (Se: `draw.rs:257`) | **fixed** `charts.rs` `spark` |
| C5 | Lines show from 410 of island | `charts.rs` `meters` | M: `apps.js` `drawPhoneIsland`: from 480 | **fixed** `chrome.rs` `SPARK_MIN` |
| C6 | Unpicked segments in the foreground colour | crop y 320–410 | M: `.segs .seg { color: var(--fg2) }`, `.seg.on { color: var(--fg); font-weight: 700 }`; marker `var(--pressed)`, radius nested(control, 3) (S: `page.rs:517` `segmented`) | **fixed** `chrome.rs` `segments`, each a touch-high hit area |
| C7 | "Sort by" button (under 380 wide) has no fill of its own row height and a chevron that points right | `chrome.rs` `sort_button` | M: `.menu-btn` (42 high, control fill, `Sort by` secondary, value bold, down chevron 16) | **fixed** in code (`chrome.rs` `sort_button`); **not rendered**: it needs a window under 380 units |
| C8 | Memory reading can pass 100% ("4238%") | `before/portrait-stress.png` | stress set: very large value; a share of the phone ends at 100% | **fixed** readings end at 100% (`before/portrait-stress.png` → `dark/portrait-stress.png`) |

## D. Section label

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| D1 | Total ends 14 from the island's edge; values end 12 from it (3 px apart at 2x) | crop x 1050–1190, y 480–600 | M: `.sec-label { padding: 12px var(--row-pad) 2px 14px }`; P: `parts.rs:127` `group_label` | **fixed** `rows.rs` `label_row` |
| D2 | Label line is 19.5 high, so the first row sits 1 unit high | tile top 96 px under the island top against 98 px | M: `.sec-label { line-height: 20px }` (34 with its padding) | **fixed** crop `crops/label-row.png`: tile 98 px under the island top, as the mock-up |
| D3 | A section without a reading shows "–" as its total | Simon's screenshot, "Android –" | no number to show: no total. M: `rows.js` `sectionSum` skips missing values | **fixed** `model.rs` `Values::total`; `dark/portrait-android.png` |
| D4 | Battery total is a bare percent | `rows.rs` `Row::Label` shows "about 4.9%" only on the phone list | M: `format.js` `about()`: "about 35%", "under 1%" | **fixed** `dark/portrait-battery.png` |
| D5 | In the table the label starts at 14, not on the names' edge; on a desk it is 15, not 13 | `before/landscape-apps.png`, `before/desk-apps.png` | M: `.tbl .sec-label { padding: 10px var(--row-pad) 2px var(--name-x) }`, `.app.pointer .tbl .sec-label { font-size: 13px; padding-top: 8px }` | **fixed** `table.rs` `table_label` |
| D6 | Filter labels read "Apps · 1", "Processes · 3" | `before/portrait-filter.png` | M: `skill/after-portrait-filter.png`: the name, and the count at the row's end in the total's place; frontend-design: no meta strings joined with middle dots | **fixed** `model.rs` `Row::Found`; `dark/portrait-filter.png` |

## E. Rows

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| E1 | The fact line has no icon (gamepad, pause, screen) | crop y 540–900 | M: `rows.js` `secondLine` + `.row .second .ic` (14, gap 6) | **fixed** `rows.rs` `second` |
| E2 | Second line repeats the island's name or a useless count: "Android, 1 process", "System, 2 processes", "App, 12 processes"; with no Denial API a game shows its unit name | Simon's screenshot; `before/portrait-offline.png` | M: `rows.js` `secondLine`: open apps say their kind, Android rows nothing, services their unit; the count only above 1; a row with nothing to say is one line (`.row.one`) | **fixed** `model.rs` `fact`; test `second_line_never_repeats_the_island` |
| E3 | A zero or missing value is bold in the foreground | Simon's screenshot ("–" in bold) | M: `.row .value.zero, .col.zero { color: var(--fg2); font-weight: 400 }` | **fixed** `model.rs` `Values::quiet` |
| E4 | No track on a row without a reading, so the tracks do not form one column; a small share draws nothing | Simon's screenshot: Android rows have no meter | M: `.app[data-mark="meter"] .row .track` is always drawn; `--vcol-w`: "every track and every value edge is on one x down the list" | **fixed** the track always shows; a share above nothing shows at least a 4-wide dot (`parts.rs` `meter`). The dot is a change from the mock-up, which draws a sliver under one unit |
| E5 | Name line box 20.8, centred: name sits 1 unit low | name centre 24 px under the tile top against 22 px | M: `.row .name { line-height: var(--lb) }` (20 + 2 + 18 = the 40 tile) | **fixed** |
| E6 | Badge 2 outside the tile, no edge | crop x 40–160 | M: `.tile .badge { right: -4px; bottom: -4px; box-shadow: inset 0 0 0 var(--edge-w) var(--edge) }`, chip glass | **fixed** `parts.rs` `tile` |
| E7 | Service tiles: glyph in secondary at 0.56; one glyph for every service | `before/portrait-apps.png` Background, System | M: `.tile { color: var(--fg) }`, `ui.js` `tile`: 0.58; a glyph per kind of service (`data.js`) | **fixed** `parts.rs` `service_glyph` (Korri, Denial, Droidloom, kernel, Syncthing, session, sound, network, modem, storage; else sliders) |
| E8 | "Show 1 more" (four rows hide one), regular weight, 14 | `before/portrait-apps.png` Background | M: `apps.js` `drawSection`: closed only above four rows; `.more-row .fg { font-weight: 700; font-size: 15px }` (13 on a desk) | **fixed** `model.rs` (closed only above four rows; test `sections_close_only_above_four_rows`) |
| E9 | Swipe button: red, the row's full height, square | `gestures.rs` | M: `.row .swipe-close` (accent, the row − 12 high, control radius, bold, INSET from the edge) | **fixed** `dark/portrait-swipe.png` |
| E10 | "Not closing": a red 128-wide panel beside a narrowed row | `gestures.rs` | M: `.row .inline-force` (36 high, control fill, bold 14) in the row, the rest of the row dimmed (`.row.dimmed`) | **fixed** `dark/portrait-closing.png` |
| E11 | Battery values "3.6%", "0.2%" | `before/landscape-apps.png` | M: `format.js` `batt()`: an estimate is a whole number, "<1%" under one | **fixed** `model.rs` `estimate` |
| E12 | Memory values need more than the 60 value column; the name loses width unevenly | `rows.rs` `min_w(60)` | M: `apps.js`: `--vw` 72 for memory in a list, else 60 | **fixed** `rows.rs` `value_width` |
| E13 | A marked row is filled with the control fill, as a hovered one | `rows.rs` `task` | M: `.row.marked .name::before { content: '● '; color: var(--accent) }` | **fixed** in code; **not rendered** (a mark needs the Space key) |
| E14 | Focus ring 1 wide at the control radius | `before/desk-apps.png` | M: `.row.focus .fg { outline: 2px solid var(--accent); border-radius: var(--r-panel) }` (S: `panel` nested(18, 8)) | **fixed** `rows.rs` `row_ground`; `dark/desk-apps.png` |

## F. Android rows

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| F1 | Android processes without a launcher entry are rows of their own, named by the raw process name (".adservices", "android.ext.services", "android.process.acore") | Simon's screenshot | M: `data.js` `androidsys`: one row "Android system", N processes, the Android glyph on the control fill | **fixed** in the app's model, not in the sampler: `model.rs` `fold_android` (test `unnamed_android_processes_fold_into_one_row`); `pairs/phone-android-gpu.png`. The cause is in denial-procs, see the report |

## G. Tab bar

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| G1 | Processes shows a window-layout glyph and Graphs a progress arc (reads as "loading") | crop y 2470–2689 | M: `chrome.js` `ICON` (`tree`, `graph`), `icons.js` | **fixed** two icons added to denial-look-gpui (`Icon::Tree`, `Icon::Graph`, the mock-up's shapes) |
| G2 | Pill and label centred in the 52: pill 5 from the top; glyph 19; label line 1.3 | same crop: pill top 11 px under the bar's edge against 14 px | P: `chrome.rs:19-21` `PILL_TOP 6`, gap 2, glyph 20, label 11 medium / bold; M: `.tabbar` | **fixed** `chrome.rs` `tabs`; crop `crops/tab-bar.png` |
| G3 | Rows end under the bar with no cue | Simon's screenshot | P: `chrome.rs:271` and M: `.tabbar`: the bar's top edge (`EDGE_WIDTH`, foreground at `edge_alpha`) and the cut row are the cue; C: `parts.rs` "It scrolls under the groups … never faded" | **kept** as Packages and the mock-up have it: the bar's edge and the cut row. A fade would break upstream's "never faded". What made it look broken in the screenshot was H1 (a bar in the island colour over the rows) and R1 |

## H. Notices

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| H1 | A notice is a 40-high bar in the island colour across the list, over the rows and against the tab bar, 15 text, never leaves | Simon's screenshot ("pkexec must be setuid root") | M: `sheets.css` `.notices` + `dialogs.js` `noticesHtml`: a chip (L: `chip`, `CHIP_TEXT` 12), centred, INSET above the tab bar, error text with the alert glyph, gone after `motion::NOTICE` | **fixed** `dialogs.rs` `notice_layer`; `pairs/phone-notice.png` |
| H2 | On a desk the notice is the same bar | `app.rs` `render` | M: `desk.css` `.fnote`: a glass group in the footer, the alert glyph in the error colour, Dismiss; it stays | **fixed** `dark/desk-notice.png` |

## I. Processes view (phone)

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| I1 | "Sort by CPU" is bare text with a right chevron; Tree has no glyph; the row is 48 high | `before/portrait-processes.png` y 250–330 | M: `tree.js:153-155` + `.chip.tap` (three chips, 32 high, tree glyph 14, down chevron 14) | **fixed** `table.rs` `chips` |
| I2 | Tree guides are nested boxes' left borders in the control fill; no elbow; deep rows show "+1 " as text | same shot | M: `.guides i`, `.guides i.elbow` (1-wide separator lines, an 8 elbow at the row's middle), `.deep` (11, 22 wide) | **fixed** `rows.rs` `leading`; `model.rs` `Row::Task` carries "last child" |
| I3 | Hairline between rows starts at the guide, not at the name | same shot | M: `--sep-x`: "the hairline starts at the name" (README round 2) | **fixed** |

## J. Table (landscape phone and desk)

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| J1 | Header is 48 high with a 10 gap above it from an empty summary item: 34 units of list lost in landscape | `before/landscape-apps.png` y 230–400 | M: `.thead { height: 24px }` with a 48 hit area (`.thead button::after`); intrinsic rule 6: space yields first | **fixed** the header starts the list and is 24 high: the first island starts 34 units higher (`pairs/landscape-apps.png`) |
| J2 | Touch table names are 14 regular | `before/landscape-apps.png` | M: `.row .name { font-weight: 700 }`; only `.app.pointer .row .name` is 14 regular | **fixed** |
| J3 | Zero and missing cells in the foreground; an app's state in secondary; a resting process state in the foreground | `before/desk-apps.png`, `before/desk-processes.png` | M: `.col.zero`, `.row .col.rest { color: var(--fg2) }` | **fixed** `model.rs` `Line::rest` |
| J4 | Cells touch (no gap); sort arrow is a text "↓" | `before/landscape-apps.png` header | M: `.thead { gap: 12px }`, `.row .fg { gap: 12px }`, `apps.js` `drawHead` (down / up glyph 12) | **fixed** `table.rs` `header` |
| J5 | No meter in the name cell | `before/desk-processes.png` | M: `.tbl .row .text > .vcol` (the meter ends the name cell while the cell is 255 or wider) | **fixed** while the name cell is wider than 300, as the mock-up's shots show it (process tables; not the apps table at these sizes) |
| J6 | Footer line starts at the row pad | `before/desk-apps.png` | M: `.footer { padding: 0 0 0 var(--name-x) }` | **fixed** |
| J7 | Processes chips row is 48 high above the header | `before/landscape-processes.png` | M: `.chip-row { min-height: 32px }` | **fixed** |

## K. Desk list (Settings' wide layout)

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| K1 | View tile corner 8; line under the title 13 | `before/desk-apps.png` x 0–800 | M: `desk.css` `.ntile { border-radius: var(--r-control) }`, `.ntext .nd { font-size: 14px; line-height: 18px }`; S: `parts.rs` `tile` | **fixed** |
| K2 | No "/" hint in the field | same crop | M: `.kbd` (P: `parts.rs:163` `trailing`) | **fixed** under a pointer |
| K3 | View glyphs as G1 | same crop | M: `chrome.js` `renderNav` | **fixed** |

## L. Detail

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| L1 | On a wide phone shape the side sheet starts at the top group and runs to the gesture zone: it covers the search bar, the menu button and the Graphs tab | `before/landscape-detail.png` | M: `overlay.js` `placeSide`: from the first island's top to INSET above the bars, CONTENT_EDGE from the side | **fixed** `sheets.rs` `sheet`; `pairs/landscape-detail.png` |
| L2 | Grab bar 10% of the width, 3 high, in secondary, at the sheet's top edge | `before/portrait-detail.png` y 840–880 | M: `.bsheet .grab` (20 high, bar 36 × 4, the foreground at 0.30) | **fixed** |
| L3 | Head: tile 40, title 18, buttons 40 with 20 glyphs | same shot | M: `.sheet-head` (tile 46, `.t1` 20 / 24 bold, `.t2` 13 / 18, `.ibtn` 48 with 22) | **fixed** |
| L4 | Stats: 24 numbers, no line between the columns, "about · since unplugged" under the number | same shot y 1000–1380 | M: `.stats`, `.stat` (pad 10 / 12, 12 / 26 / 12, a hairline cross), `sheets.js` `estimate` (a small "about" before the number) | **fixed** `sheets.rs` `stats` |
| L5 | Graph: "CPU" regular; the line is drawn against the whole phone, so a 25% app is a flat line at the bottom | same shot y 1420–1800 | M: `.sub-island .lab` (15 bold), `sheets.js` `groupSheet`: scaled to the app's own peak × 1.15, the peak said in words | **fixed** `sheets.rs` `cpu_graph` |
| L6 | Facts: 17 glyphs, 10 gap, 10 pad; "Runs as" shown for one's own apps too, with a person glyph | same shot y 1840–2140 | M: `.facts { gap: 8px; padding: 4px 12px }`, `.fact { gap: 12px; font-size: 14px; line-height: 20px }`, `.ib` (a box one line high), lock glyph, only for another user | **fixed** except one point: the unit name stays in the regular face (the mock-up sets it in the fixed-width face inside the sentence) |
| L7 | "Processes (17)" is loose text on the sheet; its rows are sheet-coloured islands 12 from the side | same shot y 2180–2840 | M: `.sub-island` panel (S: `parts.rs:367` `panel`): label 15 bold, "Show all" 13 bold accent, rows 48 high, 14 text, the value 13 secondary, hairline from 12 | **fixed** five rows before "Show all", as the mock-up |
| L8 | Command: links 15 regular; text not clamped to three lines; body in secondary | same shot | M: `.chip-link` (13 bold accent, 16 apart), `.cmd` (13 / 18, mono, `.clamp` three lines) | **fixed** (the three-line clamp is **not rendered**: the fake's commands are short) |
| L9 | Sheet body 12 from the sides, parts 10 apart | same shot | M: `.sheet-body { padding: 0 8px 8px; gap: 8px }` (S: `CARD_INSET` 8) | **fixed** the body is a `gpui::list` of its own, as Packages' sheet |
| L10 | Action button label regular-bold mix, 16 pad | same shot | M: `.btn` (48, control radius, bold, pad 18, gap 8, lock 18); the game's action reads "End game session" | **fixed** |

## M. Confirm

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| M1 | Parts 10 apart, buttons 16 pad regular weight, text 15 | `before/portrait-confirm.png` y 2880–3450 | Me: `messages/parts.rs:283` `dialog` (gap 7, buttons 9 lower, INSET apart); M: `.confirm p` (14 / 20), `.btn` bold, pad 18 | **fixed** `dialogs.rs` `confirm_layer` |
| M2 | "User: korri. Denial asks for your password first." without the lock | same crop | M: `dialogs.js` `confirmHtml` `.who` (lock 16, "It runs as korri. Denial asks for your password first.") | **fixed** |

## N. Menus

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| N1 | Phone menu is a raised island over a dimmed screen | `before/portrait-offline.png` | M: `sheets.css` `.menu` + C: `recents.rs:350` `menu`: a glass group, p 4, no dim; raised on a desk (`desk.css`) | **fixed** `menus.rs` `menu_layer` |
| N2 | Items have no glyph; a tick is the text "   ✓"; 14 pad | same shot | M: `.menu button` (48, pad 12, gap 12, glyph 20 secondary, tick 18 at the end) | **fixed** |
| N3 | Keys is one text block with "·" | `controls.rs` `KEYS` | M: `.keys-list` (key pills and their words in two columns) | **fixed** `dark/portrait-keys.png` |

## O. Graphs

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| O1 | Graph 56 high | `before/portrait-graphs.png` | M: `graphs.js` `graphsHtml` (64) | **fixed** |
| O2 | Memory bar in accent and secondary; "Cache" at the far end; a hairline, then "Swap 0.00 GB of 11.9 GB" | same shot y 1060–1560 | M: `.membar .apps` (foreground .9), `.cache` (.35), "Cache" under its part, `.swapline` (2 high), "Swap 0 of 11.9 GB" | **fixed** |
| O3 | Core bars: the level is a pill inside a pill | same shot y 820–980 | M: `.cores i { overflow: hidden }`, `.cores i b` (a level cut by the bar's shape) | **fixed** |
| O4 | "about 2 h 30 min left" | same shot | M: `graphs.js`: "About 2 h left" (sentence case) | **fixed** |

## P. States

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| P1 | "No apps open" centred in a 136 box | `before/portrait-empty.png` | M: `.empty` + P: `parts.rs:178` `notice` (46 tile, title 20, a line in secondary; centred only on a desk) | **fixed** `rows.rs` `empty` |
| P2 | Loading: six separate islands, each with one bar | `before/portrait-loading.png` | contract §1 "skeleton rows": one island of rows | **fixed** `rows.rs` `skeleton` |

## Q. Tune

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| Q1 | Covers 85% of a dimmed app; title 16; Reset and Done unfilled; the picked option is the control fill and the others are bare | `before/portrait-tune.png` | M: `sheets.css` `.tune` (0.42 of the height, the app live above it, title 20 / 24 bold, buttons on the control fill, `.btn.sel` pressed fill) | **fixed** with the steppers kept; `dark/portrait-tune.png` |

## R. Found while fixing

| # | Defect | Evidence | Should follow | Status |
|---|---|---|---|---|
| R1 | The tab bar ended at the plan's whole-number height. The phone's window is 486.4 × 1075.2 px at apps scale 1.25, so in landscape (540.44 units high) the bar stopped 0.44 unit short and one pixel row of list text showed under it | `before/landscape-processes.png`, last pixel row; `before/portrait-apps.png` y 2680–2689 | P: `chrome.rs:262` the bar is anchored to the window's bottom edge | **fixed** `chrome.rs` `tabs` (`bottom_0`) |
| R2 | On the phone list, "Sort by" offered State and User, which a list has no column for | `dark/portrait-sort.png` first take | M: `dialogs.js` `menuItems('sort')`: the four measures | **fixed** `menus.rs` |
| R3 | Desk filter: Clear inside the field; result rows bold 16 with a 40 tile in a 48 row | `before/desk-filter.png` | M: `chrome.js` `wideTop` (Clear after the field), `.app.pointer .row .name` (14 regular), `.results-grid { --tile: 32px }` | **fixed** `chrome.rs`, `rows.rs` `row_tile` |
| R4 | A process's detail said "0.0 cores" | `dark/portrait-process.png` first take | M: `sheets.js` `procSheet`: two decimals for one process | **fixed** `sheets.rs` `stats` |
| R5 | A swiped row was see-through: its action showed under the value before the row had left | code: `gestures.rs` `swipe` | M: `.row .fg { background: var(--raised) }` | **fixed**; `dark/portrait-swipe.png` |

## Count

81 found (76 in the first pass, 5 while fixing). 80 fixed, 1 kept (G3). Of the 80, three are fixed in code and not rendered (C7, E13, the clamp of L8), and one is fixed but for one point (L6, the unit name's face).

## After shots and pairs

- `shots/app-fix/dark/` and `shots/app-fix/light/`: 52 scenes each, at 608 × 1344 lp (26 portrait), 1344 × 608 lp (10 landscape) and 1440 × 900 lp (16 desk), drawn at 2x (1216 × 2688, 2688 × 1215, 2880 × 1800 px). `shots/app-fix/glass/`: five scenes with transparency on, as a sanity check.
- `shots/app-fix/pairs/`: 40 images, mock-up | before | after with the panel named on a strip (`-light` has before | after: the mock-up has no light shots). `pairs.sh` rebuilds them.
- `shots/app-fix/crops/`: mock-up over before over after, same rectangle, for the top group, the Phone island, a label with a row, and the tab bar.

| Component | Crop or shot | Verdict |
|---|---|---|
| Top group | `crops/top-group.png` | Matches: bar 55 units, glyph 22 at 16, placeholder on the mock-up's x |
| Phone island | `crops/phone-island.png` | Matches: 90 units high; captions and values on one baseline; three lines; unpicked segments in secondary |
| Label and row | `crops/label-row.png` | Matches within 1 px: tile top, name line, fact glyph centred on the second line, track and value on the name's line, total on the label's baseline |
| Tab bar | `crops/tab-bar.png` | Matches: pill 6 under the edge, glyphs, labels |
| One-line row | `pairs/portrait-apps.png` (Maps) | Name and value centred on the tile; zero in secondary |
| Process tree | `pairs/portrait-processes.png` | Matches: chips, guides, hairline from the name |
| Detail | `pairs/portrait-detail.png` | Matches but for the "⋯" (kept) and the unit's face (L6) |
| Confirm | `pairs/portrait-confirm.png` | Matches |
| Menu | `pairs/portrait-more.png` | Matches; "Sort by" and "Keys" are extra items the plan gives |
| Filter | `pairs/portrait-filter.png` | Matches |
| Graphs | `pairs/portrait-graphs.png` | Matches |
| Touch table | `pairs/landscape-apps.png` | Matches the mock-up's layout: header at the list's top, names bold, zero quiet; the first island 34 units higher than before |
| Desk table, list, side sheet | `pairs/desk-apps.png`, `pairs/desk-detail.png`, `pairs/desk-processes.png` | Match |
| Notice | `pairs/phone-notice.png`, `dark/desk-notice.png` | A chip over the tab bar; a footer line on a desk |
| Light appearance | `light/*.png` | Holds. The accent of Simon's dark theme is weak as a data colour on white (meter fills, graph lines); that is the theme's accent, as Sensors would draw it |

## Left

| What | Why |
|---|---|
| The unit name in the fixed-width face inside "Unit …" (L6) | Two faces in one wrapping line need a styled-text run; the line wraps correctly in the regular face |
| The inline graph column of a very wide phone shape (`p.inline`, from 1100 units wide and 600 high) keeps four islands | The mock-up draws one island with hairlines there (`.graph.all`). No device in the brief reaches that shape; not rendered |
| Strip and tiny shapes (window under 240 units, or under 260 high and over 600 wide) | Not audited: `--shot` has no such shape. Their buttons and type follow the new parts |
| Rows format their values while they are built | As before this pass. AGENTS.md rule 7 would keep the texts in the model; not changed here |
| On the phone itself | Nothing was run on asama. Touch, the keyboard inset and the real sampler's rows are checked only through the `android` fixture |

## Not counted as defects

| What | Why |
|---|---|
| Sliders in Tune (mock-up) against steppers (app) | Settings' slider is private to Settings; the steppers give every value. A look-only pass does not add a control |
| "⋯" in the detail head (not in the mock-up) | It is the only way to the signal and priority actions of a process on a phone; removal would lose a capability |
| Sheet is always 85% high (mock-up: as high as its content, at most 85%) | The body is a virtual list; at 608 × 1344 the content passes 85% anyway |
