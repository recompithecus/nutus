# asama process manager — design audit ("AI slop" pass)

Scope: look only. The information model, views, gestures and `plan(w, h)` stay as Simon approved them.
Shots: `shots/deslop/before-*.png` (2x, clock held at 20.7 s, the phone's own fonts). After shots: `shots/deslop/after-*.png`. Crops: `shots/deslop/crop-*.png`.
Baseline read for this audit (source, not screenshots; the repos hold no app screenshots):
`denial-look/src/lib.rs`, `denial-look-gpui/src/lib.rs`, `apps/packages/src/packages/{parts,chrome,tabs}.rs`,
`apps/settings/src/settings/{parts,page}.rs`, `apps/settings/src/settings.rs` (wide layout), `apps/sensors/src/{sensors,draw}.rs`,
`denial/docs/MOBILE_APP_MATERIALS.md`, the top bar's `_MeterModule` and `_SparklinePainter`.

Clusters are the six in `frontend-design` "Process". Principles are its section names.

## 0. Found first: the mock-up was not showing the phone's type

| Fact (verified) | Effect | Fix |
|---|---|---|
| asama has only DejaVu fonts (`fc-list` as simon: DejaVu Sans Book and Bold, Mono, Serif). denial-look's `FALLBACK_FONTS` ends at DejaVu Sans, so every Denial app on the phone draws in DejaVu Sans. | The page asked for weight 600. On the phone that becomes DejaVu Sans **Bold**. zao's headless browser has DejaVu Sans Book only, so every earlier shot in `shots/` showed regular weight where the phone shows bold. Nobody had seen the phone's real weights in a shot. | `@font-face` for DejaVu Sans 400/700 and DejaVu Sans Mono: `local()` first, then the three files copied from asama into `site/fonts/`. Weights are written as 400 or 700 only. Font stack in denial-look's order. |
| `?seek=<ms>` never drew a first frame (the loop skipped `frame()` while held). | A held page was blank. | One frame is drawn on load. |

## 1. Tells, one row each

| # | Shot | Tell | Cluster / principle | Verified against the baseline | Fix |
|---|---|---|---|---|---|
| 1 | before-portrait-apps, before-desk-detail | The eye lands on chrome: the lavender `CPU` segment (portrait), the `Apps` segment, the core bars and `End game session` (desk). The row fill at 0.14 is the faintest lavender on the screen. BRIEF eye-flow says: the top row's fill and value first. | "Spend your boldness in one place"; eye-flow table | Settings' `segmented` uses an accent marker, so the mock copied a real component. But BRIEF §3 wireframe says "measure segments (control fill)" and §4 says "no filled button on the list". | Segment marker is the foreground at PRESSED_FILL 0.16, text stays foreground (both the measure switch and the top-group tabs). Core bars become slim. Row fill default 0.14 → 0.20 (see section 6 for why not more). The tab bar's accent pill (Packages) and the sheet's one primary button stay. |
| 2 | before-portrait-apps, before-desk-apps | Black pill above every island with a number in it: `Open apps 35%`. Four pills read as badges, and the total floats away from the column it sums. | 5 (template chrome: a label above every block); "A mark explains itself" | Chip on the canvas is real (Settings `chip_row` on a phone). But Settings swaps it for a heading in line with the rows when wide, MOBILE_APP_MATERIALS says "a label that belongs to one island goes inside it", and Packages puts `group_label` (15 bold) inside the island. | Packages' `group_label` inside the island, sentence case. The section total moves to the row's end, in the value column, secondary. On the table the label row carries a subtotal in every numeric column. |
| 3 | before-portrait-apps, before-portrait-graphs | Small accent-coloured `%` after every number (38%, 78%, 50%, 64%); accent captions on the small meters. | 4/6 (dashboard stat styling) | Half true to the baseline: the top bar's `_MeterModule` draws the percent sign in the caption style, but its caption colour is `lerp(textSecondary, accent, 0.35)`, not the accent. Sensors draws a unit ("lx") in secondary. Nothing in the baseline draws a full-accent unit. | One number style: the `%` has the size, weight and colour of its digits. Small-meter captions use the top bar's caption colour (#C2BACF). Island captions in the Graphs view stay accent text, as Sensors' `label` and Settings' `caption` are. |
| 4 | before-portrait-graphs, before-portrait-detail | Gradient wash under the sparklines. | 4 (gradient wash as decoration) | **Baseline, kept.** Top bar `_SparklinePainter`: 1.5 line, accent 0.35 → 0. Sensors `draw::light`: 2 line, accent 0.32 → 0. | Kept, with the baseline's two sets of numbers (small meters 1.5 / 0.35; in-app graphs 2 / 0.32). The app's own sparkline in the detail gets its peak as a word (`peak 28%`), because it is scaled to itself. |
| 5 | before-desk-apps, before-portrait-detail | Every zone is the same rounded island with the same shadow: four graph islands in the desk column, four stat boxes in the sheet, three more boxes under them. | 4 (SaaS-card kit); "Divide zones with … the system's own surface tiers" | BRIEF desk wireframe draws **one** `Phone` island for the whole graph column. Settings has a second tier: `panel` (foreground 0.05, radius `nested(18, 8)` = 10, `CARD_INSET` 8) inside a card. | Desk: one Phone island, hairlines between CPU, Memory, GPU and Battery. Sheet: the four stats are one panel with a hairline cross; panels use Settings' `panel` tokens. Portrait: the measure switch moves into the Phone island (a control belongs in an island, MOBILE_APP_MATERIALS). |
| 6 | before-portrait-apps | Tiles: `H` and `B` letters on grey, a globe, an arrow for Telegram, the **same** message bubble for Teams and Signal. The tile does not say which app it is. | "Every visual encodes something" (the tile's line is "identity") | Packages `tile`: the app's icon; an app without one, its initial in bold on `palette::avatar(key)`, radius 0.24 × side. Settings `tile`: a glyph on the control fill, for things that are not apps. | Apps (Korri game, web app, Android app): initial on their avatar colour, exactly Packages' fallback. Services and system rows: glyph on the control fill, as Settings. The two tile kinds now encode app or service. |
| 7 | before-portrait-apps, before-desk-apps | Corner badge: a dark rounded square cut into the tile, 14 lp glyph; on the desk an 11 lp speck under every tile. | "A mark explains itself"; quality floor | Not in the baseline. BRIEF asks for the Android / Gamepad glyph in the tile's corner. | Phone: a round black badge (the chip's glass), 16 lp, glyph 11, sits on the corner and reads on any ground. Desk rows (22 lp tile): no badge; the User column already says korri or 101xx. |
| 8 | before-desk-apps, before-landscape-apps | `about 31%`, `about 7%`, `about 2%` down the Battery column; `about 31%` at 26 bold in the sheet. | "More on writing": each element one job; text budget | BRIEF: battery share is an estimate and keeps the word "about". | The word is said once per view: column header `Battery estimate`; on the phone the section total reads `about 35%`; in the sheet a small `about` before the number. Cells are plain numbers. |
| 9 | before-portrait-apps | Second line repeats what is beside it: `Paused, still using 3% CPU` next to the value `2.7%` (and the two disagree); `Android` under the `Android` label; `Android, 71 processes`. | "One signal per meaning on a row" | BRIEF copy has `Paused, still using 4% CPU` and `Android`. | Under the CPU measure: `Paused, still using CPU` (the value is the number). Under other measures the number is given, with the same format rule (`2.7%`). Rows in the Android island say only what the label does not: `71 processes`, or nothing. |
| 10 | before-desk-processes | `Sleeping` 28 times down the State column, every name in bold. | text budget; hierarchy | No dense table in the baseline. Settings' wide list uses regular titles. | Resting state (`Sleeping`) in secondary, like `0%`. Names are regular weight at pointer density; bold stays for the phone's two-line rows (Packages `two_lines`). |
| 11 | before-desk-apps | `Sort: CPU ▾` chip inside the top group, beside headers that already show `CPU ▾`. A chip on a glass group. Filter field 1,200 lp wide. Name column 900 lp from its values. | "One signal per meaning"; intrinsic rule 7; 6 | MOBILE_APP_MATERIALS: "A chip sits on the frost, never on an island". Settings caps a page at `DETAIL_MAX_WIDTH` 960: "a row's value stays near its name". | Sort chip removed where headers show (plan.js; F6 and the headers remain). Field capped at 420. Table capped at 960. |
| 12 | before-portrait-apps | Two orders for the same four measures: meters `CPU GPU Memory`, switch `CPU Memory GPU Battery`. | consistency | — | One order everywhere: CPU, Memory, GPU, Battery (meters, switch, columns, stats, graphs). |
| 13 | before-portrait-processes, before-desk-processes | Row hairlines cut through the tree guides; `pid 1 root 1 thread` runs together; `Ended. steam.exe has not collected i` is cut without an ellipsis. | measure, do not eyeball; "truncates with the full value reachable" | Packages: the separator starts where the text starts. | Hairline starts at the name. `pid 1, root, 1 thread`. Ellipsis on the second line. |
| 14 | before-portrait-apps | A 1 to 2 lp lavender sliver at the left edge of rows under 0.5%: reads as a border defect or an accent stripe. | 6 (accent stripe on the left edge) | — | No fill under 8 units wide (under the corner radius in the rounded strip and card cells); the number carries it. |
| 15 | crops | Spacing off one scale (2/3/4/5/6/7/8/10/12/14 mixed); icons nudged with `margin-top: 1px`; tile 40 in a 48 row (landscape). | "Measure alignment"; `height: 1lh` | Baseline numbers: INSET 6, CARD_INSET 8, ISLAND_GAP 10, ROW_PAD/GAP 12, PAD 16. | Layout gaps from 2, 4, 6, 8, 10, 12, 16. Component insides keep the baseline's own numbers (chip 3 × 11, field 11, button 18, row 9). Icons sit in a box one line high. Tile 32 in 48 rows. Tabular figures on the whole app. |
| 16 | before-desk-detail | Hades command line is invented (`Proton - Experimental`, `/home/korri/.local/share/Steam`). | real content | `data/snapshot.txt` line 84: the session is `korri-nested-sandbox … korrid plugin-launch …/steam/plugin/plugin.ts "{…}"`, 5 kB. Proton is `cachyos 11.0-20260601-slr-arm64`. | The Hades row shows the unit's real command (it is also the true longest-command stress case). `Hades.exe`'s own argv was not captured (`ps` printed `comm`), so that process shows `Hades.exe` only. |
| 17 | before-landscape-keys | `2 of 555` twice: in the field and in the keyboard's middle strip. | "Never duplicate what the container already shows" | — | The field keeps it. |
| 18 | before-portrait-noapps | Empty state is two bare lines at the top-left of an island. | 6 (empty state in the corner) | Packages `notice`: 46 tile with a glyph, title 20 semibold, body secondary, padding 21 / 24 / 20, left aligned. | Packages' notice. |

## 2. Candidates checked and kept

| Candidate | Verdict | Source |
|---|---|---|
| Gradient under sparklines | Baseline. Kept. | top bar `_SparklinePainter`, Sensors `draw::light` |
| Black top group, black menus and long-press group | Baseline with Simon's `transparencyMode: off` (`group_alpha` = 1.0 on glass #000). Kept. | `Look::group_alpha`, `glass_group` |
| Accent pill in the tab bar | Baseline. Kept. | Packages `tab_bar` |
| Accent text for `Show all`, `Copy`, `Show 11 more` | Baseline (`Kind::Action` rows: accent text, semibold). Kept, and `Show N more` now uses it too. | Settings `page.rs` |
| Glass pill buttons on the canvas (Processes: `Tree`, `Sort by CPU`) | Baseline on a phone (Settings `action`: "glass on the frost as a chip is"). Kept. | Settings `parts.rs` |
| Accent caption inside a graph island | Baseline (Sensors `label`, Settings `caption`), in sentence case by Simon's rule. Kept. | `sensors.rs`, `parts.rs` |
| One accent primary button in the sheet; DESTRUCTIVE only on the confirm | BRIEF and baseline. Kept. | Packages `button`, palette |

## 3. Eye-flow, before

| Screen | Lands first (before) | BRIEF says |
|---|---|---|
| Apps, portrait | the lavender `CPU` segment, then the black title bar, then the black pills | the top row's fill and value (`Hades 25%`) |
| Desk, detail open | `End game session`, then the core bars, then the `Apps` segment | name and stat tiles in the sheet; in the table the top row |
| Graphs, portrait | the eight core bars | the CPU meter (sparkline and value) |

## 4. After: one crop per unique component, with a verdict

Shots at 2x from headless Chromium on zao, with asama's own font files. Pairs: `shots/deslop/pair-<view>.png` (before left, after right) for all 30 views.
Measured in the page, in app units (not by eye): row 60 high; tile 40 at 12 from the island, 10 above and below; name at 64; value 12 from the edge; the island's total ends on the same x as the values (difference 0); islands at 12 from the window, 10 apart; top group at 6, 56 high, 10 above the first island; segment track 42, marker inset 3; second-line icon centre minus text centre 0; fact icon box 19.6 high on a 19.6 line, icon centre on the first line (difference 0); sheet panels inset 8, 8 apart; computed weights in the app: 400 and 700 only; `tabular-nums` on every number.

| Crop (`shots/deslop/`) | Component | Verdict |
|---|---|---|
| crop-top-group.png, crop-desk-top-group.png | glass top group; on the desk: tabs, capped filter field, More | Pass. Baseline glass group. Desk: no sort chip, quiet tab marker. |
| crop-phone-island.png, crop-phone-island-narrow.png | Phone island: meters and the measure control | Pass. One island, one order (CPU, Memory, GPU). Narrow: readouts without lines, `Sort by CPU` menu button in the same place. |
| crop-section-open-apps.png, crop-section-battery.png | island label row, app rows, fill, app tiles, badges | Pass. Label 15 bold inside the island, total in the value column. Staircase of fills is the only tinted area. Battery: `about 41%` once, cells plain. Open point: Telegram and Ball x Pit hash to the same purple (that is what the hash gives). |
| crop-section-android.png, crop-section-system-more.png | glyph tiles, one-line rows, `Show 11 more` | Pass. No line repeats its island's name. `Show N more` is accent text as a Settings action row. |
| crop-tab-bar.png | anchored tab bar | Pass. Packages' bar unchanged: the accent pill is kept. |
| crop-empty-notice.png | `No apps are open` | Pass. Packages `notice`. |
| crop-graphs-cpu.png, crop-graphs-memory.png, crop-graphs-battery.png | graph islands | Pass. Sensors' reading layout; ends of the graph named (`90 s ago`, `Now`); `Cache` starts under its part of the bar; core bars slim. |
| crop-tree-rows.png, crop-desk-tree.png | process tree | Pass. Guides unbroken, hairline from the name. Desk: `Sleeping` quiet, `Running` and `Ended` stand out. |
| crop-sheet-head-stats.png, crop-sheet-plot-facts.png, crop-sheet-procs.png | detail sheet | Pass. One panel for the four numbers, `about` small, peak in words, icons on the first line. |
| crop-confirm.png | Force close confirm | Pass. Unchanged in shape; DESTRUCTIVE only here. |
| crop-menu.png | More menu | Pass. Check mark is the icon set's stroke, not a text glyph. |
| crop-results.png, crop-keys-mid-strip.png | filter results, keyboard middle strip | Pass. Count shown once (in the field). The keyboard itself is a stand-in for the shell's and was not restyled. |
| crop-table-touch.png | landscape table | Pass. Header on the name's x, tile 32 in 48 rows, subtotals in the label row. |
| crop-desk-table-open.png, crop-desk-table-system.png | desk table | Pass. `Battery estimate` header, regular names, focus ring, fills. Open point: `systemd and syste…` truncates when the side sheet is open (Name keeps its 200 minimum; the full name is in the detail). |
| crop-desk-phone-column.png | one Phone island | Pass. Four parts, hairlines, readings at 17. |
| crop-desk-side-sheet.png | side sheet | Pass. Real command; one accent button, 36 high, at the foot. |
| crop-strip-cells.png, crop-tiny.png, crop-dashboard-card.png | strip, tiny, dashboard card | Pass. Same tiles and number style. The quick tile itself is the shell's and was not restyled. |

## 5. Eye-flow, after (my judgement from the shots; not tested on a person or on the phone)

| Screen | Lands first (after) | Then | What still competes |
|---|---|---|---|
| Apps, portrait (`after-portrait-apps.png`) | the Hades row: it is the first coloured thing in reading order (tile, the widest fill, bold name, `25%`) | the fills of Forgerie and Telegram, a staircase | the bold title `Apps` above it, and the tab bar's accent pill at the bottom edge (both baseline) |
| Desk, no sheet (`after-desk-apps.png`) | the Hades row's fill band across a quarter of the table, with `Open apps` in bold over it | the next two fills | the Phone column's readings, now 17 instead of 26 |
| Desk, detail open (`after-desk-detail.png`) | the sheet's four numbers at 26 bold | the focus ring and fill on the Hades row | the accent `End game session` button: smaller now, but still the one filled accent on the screen, as BRIEF asks |
| Graphs, portrait (`after-portrait-graphs.png`) | `38%` and the CPU line | the other readings down the page | nothing: the core bars are slim |

## 6. Held back

| Considered | Why it stays out |
|---|---|
| A bright edge on the end of each fill | Tried it: it cut through the second line and made the small fills look like accent stripes on the row's edge. |
| A fill stronger than 0.20 | The 13 secondary line over the fill drops under 4.5:1 (0.24 gives 4.1:1). Tune still goes to 0.30. |
| Brand marks drawn by hand for Telegram, Signal, Maps | Approximations of real icons read as fake; several are saturated blue. The tile takes a real icon when the app has one. |
| Merging the meters and the measure switch into one control | It would change the approved model (Battery has no whole-phone line). |
| Accent marker on the segments (Settings' own) | BRIEF asks for the control fill there; with the accent the chrome led the eye. |

## 7. Not fixed, and why

| Item | Why |
|---|---|
| Real app icons | A mock-up has no desktop entries, Droidloom icons or Steam art. Initial tiles are Packages' real fallback, but on the phone most rows will show icons, so this screen has more letters than the real one. |
| `Hades.exe` argv | Not in the snapshot (`ps` printed `comm`), and the game is not running now. The process shows its name only. Other processes' command lines are still the round 1 inventions "in the same shape"; only Hades was in scope. |
| Segment marker and tab pill motion | Unchanged (the marker snaps, see README deviations). No motion changed in this pass, so the takes were not recorded again; they show round 1's look. |
| The on-screen keyboard and the quick tile | They are the shell's, drawn as stand-ins in shell colours. |
| Colour collisions between tiles | `palette::avatar` has eight colours; two neighbours can match. That is the baseline's behaviour. |
| Judged on the phone | Not done. Everything here is from headless Chromium at 2x with the phone's fonts. |
