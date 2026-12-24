# asama process manager — live mock-up (PROTOTYPE, throwaway)

A Denial-first process manager for Simon's phone `asama`, built to be judged by
touch. Plain HTML, CSS and ES modules; no build step. Not production code.

- Live: **http://desk.example-tailnet.ts.net:8626/** (served no-store from `site/` by the parent's managed process).
- Brief: `BRIEF.md`. Context and real data: `CONTEXT.md`, `data/snapshot.txt`. Motion table and tokens: `DIRECTION.md`.
- **Round 6 follows Simon's Denial design skill** (`~/.agents/skills/denial-design/SKILL.md`, top of `CONTEXT.md`): where docs and code differ, what upstream's apps do. `SKILL-ALIGN.md` has the commits read, one row per value changed (source, round 5 value, now), the doc-vs-code conflicts for upstream issues, and what the newly read sources changed. Shots: `shots/skill/` (`before-*` round 5, `after-*`, `pair-*`, `guides-*`, `crops/`). Round 5's code is kept in `site/_r5/` (served at `/_r5/`), round 4's in `site/_r4a/`.
- Round 5 (`GUIDE.md`) made the written docs win; that was wrong under the skill and is reversed. `GUIDE.md` stays as the record of what the docs say.
- Spacing, radius and alignment (round 4, partly superseded by `GUIDE.md` where the guide gives a number): `SPACING.md` — the scale, the radius set, the row geometry, the three share-mark forms, and every measured defect with its fix. Shots, guides and crops: `shots/spacing/`.
- Conformance to Denial's written design standard (round 3): `CONFORMANCE.md`, one row per rule with its document and line, the conflicts and the open points. Before and after pairs: `shots/conform/pair-*.png`.
- Screenshots: `shots/spacing/` (round 4: `before-*`, `after-*`, `guides-*`, `crop-*`, `pair-*`, `share-*`); `shots/` (round 2 look; round 1 is kept in `shots/round1/`). Design audit, before and after pairs and component crops: `SLOP-AUDIT.md`, `shots/deslop/`. Takes (webm, gif, filmstrip, crops): `takes/` (recorded in round 1; the motion did not change, the look in them is round 1's).

## Views

| View | What it shows |
|---|---|
| Shell, round 6 | Units: one app unit is APP_ZOOM 0.9 × Simon's apps scale 1.25 = 1.125 lp; colours and corners resolved from his settings by denial-look's rules (`look.js`). Phone (denial-look `mobile`, Calls, Packages): the tab's search bar and the round menu at the status strip + 6, 56 high, 6 from the sides; islands 12 from the sides, 10 apart; the anchored tab bar (52 over the 41.1 gesture zone) on every shape; the detail and the confirm are modal sheets from the window's edge. Desk from 800 units (Settings' wide layout): a 320 list at the left (the search field and More in its top row, an island of view rows with what each holds), the page beside it at most 960 and centred; the page fades out and its islands rise in on a change; under 800 the phone layout. The footer and raised menus stay (no app shows a desk menu or a lasting error). |
| Shell, round 5 (superseded) | One input decides which of Denial's documents a window follows: on the phone's panel (status strip 48, gesture zone 52) it is a phone app (`MOBILE_APP_MATERIALS.md`); on a desk (no insets) it follows the application design contract (`GLASS_UI_DESIGN_SKILL.md`). All sizes are lp (no app zoom). Phone: at the top the tab's search bar and a round menu button (Graphs: only the button), at y 56, 56 high, a gutter 8 from the edges; they leave with the list as it scrolls and come back on any scroll back; the tabs are the anchored bar (52 over the 52 gesture zone) on every phone shape; tabs slide; notices are chips. Desk: a 216 navigation card at the left (below 800 an inset horizontal navigation group), small floating command groups (search ≤ 320, 24 to the actions); the content sheet starts 36% down (160 to 280) and scrolls whole; readable content 920, centred, with a page heading; a tab change fades only the contents; menus and dialogs are opaque raised; notices, errors and closes under way are in a footer. |
| Apps | Phone island: the CPU, Memory and GPU meters and, under them, the measure switch (CPU, Memory, GPU, Battery); left out under 560 high. Then one island per section: Open apps, Android, Background, System, each named inside the island (12, accent, uppercase on the phone) with its total in the value column. Each row (66: the 46 avatar): tile (an app: its initial on its own colour; a service: a glyph), name, one Denial fact (Keeps the screen on, CPU floor, Paused / Paused but busy) and, on the name's line, the share mark and the value. The share mark (Tune "Share mark") is by default a 48 × 4 meter before the value = its share of the whole phone (accent on the phone; neutral ink on a desk, where accent is for actions, selection and status); `SPACING.md` section 5 has the other two forms. Background and System start at 3 rows + `Show N more`. Wide: a table with CPU, Memory, GPU, Battery estimate, State, User columns (yield order User, State, Battery, GPU, Memory), a subtotal under each numeric column in every island's label row, and a footer readout. |
| Processes | All 555 processes as a tree (siblings ranked by their subtree, so systemd → korrid → hades-fill → … → Hades.exe comes first) or a sorted list; virtual list; 12-unit guides up to 5 levels, then `+N`. Wide: PID, User, Threads, State columns. |
| Graphs | CPU (graph, one slim bar per core in two named clusters: 6 × 3.6 GHz, 2 × 4.6 GHz), Memory bar (apps / cache / free) and swap line, GPU, Battery (W, hours left, temperature). Drawn as Sensors draws a reading. On a desk it is a destination in the navigation card. (A phone-shell window ≥ 1100 × 600 would put it in a 340 column.) |
| Detail | Phone: an island from the top group's place down to the tab bar, a gutter from the sides, the rest dimmed (drag down, ✕, Back), its action pinned at its foot; from 880 wide and 560 high a 400 side island. Desk: a 400 side sheet beside the content (the content re-centres in what is left). Head, the four numbers in one panel, 90 s CPU graph with its peak in words, Denial facts, Processes (N) with Show all, Command (3 lines, Show all, Copy), actions: Close / Force close; Korri: End game session; services: Stop service / Restart service; Denial: none (signal menu on desk). Process detail: parent chain, nice, Close / Force close; zombie: Show parent only. |
| Force close confirm | Denial's island on the tab bar (else on the gesture zone), a gutter from the sides, rest dimmed; on a wide window anchored to the bottom of the side sheet. Focus starts on Cancel. Other users (korri, root) add the Lock line and go through the Polkit step. |
| Desk footer | Fixed under the sheet, on the canvas across the whole width, at most half the body. A close under way: `Closing Telegram… 3 s` and a line that keeps moving (no percentage). An error stays until dismissed and has Details and its action (`Telegram is not closing. It did not answer Close.` with Force close; `Not closed. The password was not accepted.`). A short status (`Hades closed`) passes there for 1.8 s. The phone keeps chips, with a short form of each long notice (`Password not accepted`). |
| Sort and filter | Pull down 64 on the list, ⌕, `/`. On a desk the search group stays where it is, with the count and Clear inside it, and no keyboard shows. Field with caret and `N of 555`. Phone: the search bar becomes the field (text, count, Close). Touch: a keyboard stand-in (split halves at the sides when the screen is wide). The app is told only the keyboard's height, so nothing is laid out around the halves. Results: an "APPS · N" island and a "PROCESSES · N" island when the band above the keys holds 160, else one run of cells in columns × rows; the last island ends a gutter above the keys. Enter / Go opens the best match. |
| Strip (wide and short) | Meters + the top 1–5 rows side by side, ⌕ and More. Tiny: the top consumer and More. Everything else is in More. |
| Quick tile and desk card | `?view=tile`: the wide quick tile (text only: `Hades 26%`, `CPU 43%  Memory 50%`; liquid level only behind Tune "Load as liquid (needs an SDK change)") and the dashboard card (meters, top 3, Open Processes). |
| Ladder | `?view=ladder`: the live page in frames at 405 × 896, 896 × 405, 896 × 405 with split keys, 1440 × 900 (2880 × 1800 at scale 2), 1440 × 900 with detail, 324 × 900 (narrow-tall), 760 × 700 desk (compact navigation), 420 × 700 desk (search under the actions), 1440 × 216 (wide-short), 200 × 200 (tiny). Captions show what `plan()` decided. |

## Gestures (phone)

| Gesture | Result |
|---|---|
| Tap a row | Detail sheet |
| Swipe left (start ≥ 24 lp from a side edge) | Row follows 1:1; past 35% `Close` shows behind it; release past 70% sends Close (polite) for ordinary apps. Games, Korri, Denial, services and system rows stop at the reveal; tap Close there to get the confirm. With Liquid animations on (the default), a row pulled past an end stretches like rubber (28 at most) and gives one haptic pulse. |
| Scroll the list | The top group leaves with the content, one to one, and comes back as soon as the list scrolls back (not while the filter is in use). |
| After Close | Row stays dimmed with a pulsing `Closing…`; it leaves only when its processes exit. After 5 s: `Not closing` + inline Force close (Telegram and Ball x Pit ignore a polite close). |
| Long-press 400 ms | Row lifts, rest dims, actions: Details, Close, Force close, Show processes |
| Pull down 64 at the top | Filter and keyboard |
| Drag the sheet down (grab bar, head, or body at its top) | Closes it past a quarter or on a flick |
| Back (Escape, BrowserBack, GoBack) | Innermost first: Tune, menu, confirm, lift, sheet, filter, tab → Apps. With text in the filter and the keys up, the first Back puts the keyboard down and the second clears the filter. |

## Keys (desk, htop-like)

`↑ ↓ j k` move · `PgUp PgDn Home End` · `Enter` details (click focuses, double-click opens) · `/ F3 F4 Ctrl+F` filter · `> < ` next / previous sort column · `F6` sort menu (the column headers are the only sort control on the table) · `t F5` tree on/off · `Tab` Apps ↔ Processes · `Delete` Close · `Shift+Delete`, `K` Force close · `F9` signal menu · `F7 F8` priority (raising asks for the password) · `Space` mark · `H` idle processes · `?` keys · `Escape` back. `k` stays "move up", so kill is capital `K`. A menu opened by a key opens at its control: F6 under the sorted column's header, F9 at the focused row.

## URL parameters

| Parameter | Does |
|---|---|
| `w`, `h` | Lay the app out at this size in lp (the screen's) and scale it to fit, labelled with the size in app units. `embed=1` fills the frame exactly (the ladder uses it). |
| `pointer=touch\|mouse` | Density and desk behaviour (default: touch on a phone, mouse at w ≥ 1200 in preview). |
| `insets=0\|1` | Denial's status strip (48 lp) and gesture zone (52 lp). Default on with touch. |
| `shell=phone\|desk` | Which shell the window is under. Default: phone when the insets are on, else desk. |
| `reveal=contract\|commands` | Desk: where the page starts (Tune `sheetTop`). `commands` (default again in round 6: no app has a reveal gap) starts it at the top; `contract` is the docs' sheet top, 36% of the height, 160 to 280. |
| `unit=<lp>` | One app unit in lp. Default 1.125 (APP_ZOOM 0.9 × the theme's apps scale 1.25); 0.9 is rounds 1–4, 1 is round 5. |
| `scale=<n>` | The phone's output scale, lp per device pixel, used on the device only. Default 2 (asama's `outputs.conf`); rounds 1–5 took 3. |
| `liquid=0\|1` | Liquid animations (Tune `liquid`). |
| `mark=meter\|fill\|none` | Share mark (Tune `shareMark`): meter by the value (default), row content fills, value only with one bar in the Phone island. |
| `guides=1` | Draws the written guide's geometry over the live app, each line named with its value and doc line (orange): phone status strip 48, gutter 8, top group y 56 and 56 high, first island a gutter under it, tab bar 52, gesture zone 52, last island a gutter clear of the bars or the keys; desk navigation 8 and 216, readable start, command area 8, sheet top, the 920 column and its inset. Also each surface with its corner radius (cyan), a list's alignment lines (magenta) and each row's name line box (yellow), on a 4 lp grid (darker every 8). Works on the phone. |
| `view=ladder\|tile` | The ladder; the quick tile and desk card. |
| `tab=apps\|processes\|graphs`, `measure=cpu\|mem\|gpu\|bat`, `tree=0`, `expand=1` | Start state. |
| `sheet=<group id or pid>`, `confirm=<id>&step=polkit`, `filter=<text>`, `menu=more\|sort\|keys`, `focus=<group id>`, `tune=1` | Open a state directly (review and screenshots). Group ids: hades, forgerie, teams, telegram, signal, maps, ballxpit, androidsys, korri, tailscale, denial, … |
| `stress=loading\|noaccess\|noapps\|oneapp` | Stress fixtures (also in Tune → Stress cases). |
| `motion=0` | Reduced motion (also follows `prefers-reduced-motion`). |
| `seek=<ms>` | Load with the clock held at ms (round 2: it now draws that frame; before, a held page stayed blank). `window.seek(ms)` / `window.play()` from the console. |
| `demo=1` | Number keys play gestures through the real pointer handlers (for takes): 1 swipe-close Signal, 2 open Hades, 3 toggle sort CPU ↔ Memory, 4 long-press Signal, 5 swipe Hades (reveal), 6 Force close Hades confirm, 0 bring closed apps back. |

State (Tune values, tab, measure, sort, tree, columns, expanded sections) lives in the URL hash and localStorage `asama-procmock-r1`. A row fill of 0.14 stored by round 1 (its default) is read as the new default 0.20; any other stored value is kept. Closing, gone processes and open sheets live in memory and survive a resize or rotation.

## Tune (More → Tune; Copy puts all values on the clipboard as JSON)

| Key | Label | Default |
|---|---|---|
| tickMs | Update every | 1000 ms |
| resortMs | Re-sort every | 3000 ms |
| holdMs | Hold order after touch | 2000 ms |
| swipeReveal | Show Close at | 35 % of row |
| swipeCommit | Close at | 70 % of row |
| edgeDead | Swipe dead zone at edges (the shell's Back strip, `backGestureEdgeWidth`) | 32 lp |
| closeGraceMs | Offer Force close after | 5000 ms |
| shareMark | Share mark | `meter` (meter by the value); `fill` (row content fills); `none` (value only, one bar) |
| fillAlpha | Fill strength (Row content fills) | 0.20 |
| fillScale | Fill measures | share of phone |
| rowTouch | Phone row height | 60 (Packages: 10 + the 40 tile + 10) |
| rowPointer | Desk row height | 30 |
| sparkSeconds | Graph length | 90 s |
| tableMinW | Columns from width | 720 |
| graphsInlineW | Graph column from width | 1100 |
| tileLevel | Tile shows load as liquid (needs an SDK change) | off |
| liquid | Liquid animations (Denial's `appearance.liquidAnimations`; Simon's is on): fills pour, a swipe past an end stretches | on |
| sheetTop | Desk: where the page starts | `commands` (at the top, as Settings; the default); `contract` (the docs' 36% sheet top) |

Tune also has: Share mark, Stress cases, "Plan now" (what `plan()` decided and why), links to the ladder, the tile view and the desk size, "Bring closed apps back", Reset to defaults.

## Files (`site/`)

| File | Role |
|---|---|
| `index.html`, `style.css`, `sheets.css` | Shell and styles (denial-look tokens); these two files draw the phone |
| `desk.css` | What a desk changes: the three command groups, raised menus, cards without shadow, the footer |
| `fonts/` | DejaVu Sans Book and Bold, DejaVu Sans Mono, copied from asama: the phone's only fonts. Used only where a machine lacks one (`local()` comes first) |
| `plan.js` | **The one layout rule** `plan(width, height, tune, o)`, pure, in app units; `plan.test.mjs` checks every boundary, the code's zones and Settings' wide layout (66 checks; run on aka: `timeout 120 nix shell nixpkgs#nodejs -c node plan.test.mjs`) |
| `look.js`, `theme-settings.js`, `units.js` | Simon's theme resolved by denial-look's `Look::from_settings` and the shell's `ShellAccentPalette` into CSS variables; the settings file as data (generated by `make-theme.py` from `data/settings-defaults.json`); the app unit and the phone's output scale |
| `app.js` | Boot, sizing (app units = lp ÷ 1.125, zoomed 1.125), render loop, focus, Back |
| `chrome.js` | Phone: the top (Calls' search bar and round menu; it fades what it holds, and leaves with the scroll), the tab bar and its sliding pill, the keyboard layer. Desk: Settings' list (its top row and the views island) |
| `footer.js` | The desk footer: closes under way, errors, short statuses |
| `apps.js`, `rows.js` | Apps view, the row (fill, fact, value, columns), stable order and the re-sort move |
| `tree.js` | Processes view (virtual list, tree) |
| `graphs.js` | Graphs and the desk column |
| `filter.js`, `keyboard.js` | Filter matching and results; the keyboard stand-in |
| `overlay.js`, `sheets.js`, `dialogs.js` | Dim, detail sheet, confirm and Polkit, menus, long-press lift, notices |
| `gestures.js`, `keys.js`, `controller.js` | Pointer gestures; desk keys; taps and the keyboard's keys |
| `actions.js` | Close / Force close / End session / Stop service and what the processes do |
| `data.js`, `procs.js`, `data-seed.js`, `data-hades.js` | Seeded live data: asama's real top 120 processes plus the rest of 555; groups, facts, samples per tick; the real command line of the Hades session (`data/snapshot.txt` line 84) |
| `motion.js` | The clock, tweens, springs (closed form), `seek` |
| `small.js`, `ladder.js`, `tile.js`, `tune.js`, `demo.js`, `ui.js`, `icons.js`, `format.js`, `state.js` | Strip and tiny; ladder; tile and card; Tune; demo gestures; helpers; denial-look icons; number format; state |
| `guides.js` | `?guides=1`: the layout's lines with their upstream sources (loaded only with the parameter) |
| `_r4a/`, `_r5/` | round 4's and round 5's code, kept as "before" for rounds 5 and 6 |

Other: `take-nocs.sh` (copy of the motion-mockup take script, see deviations), `strip.sh` (cropped 10 fps filmstrips), `shot.sh` (one screenshot). Round 2: `deslop-shots.sh after` (the 30 audit shots at 2x, clock held; the `before` set was taken from the round 1 code and the script will not overwrite it), `deslop-crops.sh` (one crop per component, cut by the element's rectangle), `deslop-pairs.sh` (before and after side by side), `deslop-legacy-shots.sh` (retakes `shots/`), `crop.sh`, `join.sh`. `site.before-deslop/` is the round 1 code. Round 3: `conform-shots.sh before|after` (the conformance set; `before` is taken from `site/_before/`, a copy of `site.before-conform/`, the round 2 code, so the one server shows both), `conform-pairs.sh` (before and after side by side).

Round 4: `spacing-measure.js` (the measurement: every padding, margin, gap and radius of every visible element against the scale and the radius set, plus about 60 alignment checks, from `getBoundingClientRect` in app units), `spacing-measure.sh before|after` (runs it on 23 views; `before` is `site/_r3d/`, the round 3 code), `spacing-report.py` (unique defects and the justified exceptions), `spacing-shots.sh before|after|guides` (2x shots and one crop per component), `share-mark-shots.sh` (the three share-mark forms side by side).

Round 5: `spacing-measure.js` now checks the written guide (every check carries its doc line, or `silent: <code source>` where the guide says nothing; it also samples one tab change on the held clock), `spacing-measure.sh before|after` (30 views; `before` is `site/_r4a/`), `spacing-report.py` (per view, unique failures, the rules met), `guide-shots.sh before|after|guides`, `guide-pairs.sh`, `guide-one.sh` (one shot), `guide-sheet.sh` (side by side for review).

Round 6: `spacing-measure.js` checks against upstream's apps and tokens (each check tagged `token`, `lib`, `app`, `shell`, `docs` where code and apps are silent, or `align`); `spacing-measure.sh before|after` (35 views; `before` is `site/_r5/`); `spacing-report.py`; `skill-shots.sh before|after|guides`, `skill-pairs.sh`, `skill-crops.sh`, `skill-one.sh`, `skill-sheet.sh`; `rows-at-rest.sh` (landscape rows at rest, rounds 4–6); `make-theme.py`.

After an edit: the server sends no-store, so a reload shows it; imports carry `?v=r6`; bump it in all imports if a phone browser still caches (`sed -i 's/?v=r6/?v=r7/g' site/*.js site/index.html`).

## Deviations from the brief

| Brief | Mock-up | Why |
|---|---|---|
| `TAB_BAR_MIN_H` 560 puts tabs at the bottom by height | Round 5: the phone always uses the anchored tab bar; a desk uses the navigation card (or a horizontal group below 800) | M:121 (a tabbed app's tabs are the bar) and G:287-308 win over the brief |
| `KEYS_BAND_MIN_H` 160 vs "band 222 → columns" | The 160 is measured under the top group: band − top group − gap (222 → 130 → columns) | Otherwise 222 ≥ 160 would give rows, which contradicts the wireframe |
| GPU meter 41% with Hades 61% | App GPU = share of the GPU's capacity, so app shares add up to the meter, which reads about 75% | The two brief numbers cannot both hold |
| Phone CPU 38% | About 43% (moves 39–47) | Sum of the seeded snapshot: the Forgerie renderer at 80% of a core and Telegram busy while paused |
| Hades 2.4 GB | 3.3 GB for the Hades row (Hades.exe alone 2.2 GB in Processes) | The row sums its session: sway, Steam host, korrid plugin, Wine helpers |
| "Keeps the screen on while it is fullscreen" (Hades) | Teams (Android, a call) keeps the screen on: "Keeps the screen on while a call is open." | With the brief's fact order, Hades would show "Keeps the screen on" and lose the CPU floor line the wireframe gives it |
| Swipe reveal at 35% of the row | Reveal stops at max(35%, the Close button + 12) | The button must be fully visible to be tapped |
| Paused apps "Telegram and Maps" | Telegram (paused but busy, 4%), Signal, Maps, Ball x Pit paused | Shows both paused lines |
| App icons | Every app (Korri game, web app, Android app) shows its initial on its own colour, with the Gamepad / Android badge from 32 lp up. Services and system rows show a glyph on the control fill | This is Packages' own tile for an app without an icon (`palette::avatar`). The mock-up has no icon pipeline; the real app draws the app's icon in the same tile |
| Desk: Enter / double-click opens | Single click focuses the row; double-click or Enter opens | A click that opens a sheet would block marking and keys |
| Polkit sheet | A mock island with a prefilled password; a "Mock-up: tap to type a wrong password" link drives the failure | No real authentication in a mock-up |
| Long-press on any row | Process rows: long-press opens their detail; swipe-to-close is on app rows only | Signals for processes live in the detail and F9 |
| Segmented marker | Round 3: it slides on a spring (SNAPPY), as Settings' does | `LIQUID_MOTION.md`: springs, never durations |
| Denial's documents | Round 5 follows the written guide on every point; round 3's 18 conflicts are reversed to the guide | `GUIDE.md` section 3 lists where the guide disagrees with the code and with itself, and what it leaves open |
| Quick tile in denial-look colours | Shell colours (ShellColorScheme dark) | The tile lives in Denial's shade, not in the app |
| take.sh | `take-nocs.sh`: the same script without agent-browser's contact-sheet analyzer; contact sheet from ffmpeg scene changes | The analyzer "fell behind by more than 16 frames" on zao and the take failed |

## Round 2: the design-quality pass (2026-12-16)

Look only; the information model, views, gestures, keys, Tune and `plan()` are as approved. The audit, with sources and before and after shots, is `SLOP-AUDIT.md`.

| Changed | From | To | Why |
|---|---|---|---|
| Type | weight 600, which headless shots drew as regular | DejaVu Sans Book and Bold, as the phone has them | asama has only DejaVu fonts; every Denial app there draws in them. Shots now show what the phone shows |
| Where the accent goes | selected segment, top-group tab, core bars, `%` signs, meter captions | the row fill, graph lines, the tab bar's pill, the sheet's one button, text actions | BRIEF: "measure segments (control fill)"; the top row must lead |
| Row fill default | 0.14 | 0.20; no fill under 8 units wide | 0.20 is the most that keeps the second line over it at 4.5:1; a 1 to 7 unit sliver read as an edge stripe |
| Section name | black chip above the island with a number in it | inside the island (Packages `group_label`), total at the row's end; subtotals per column on the table | one island, so the label goes inside it (MOBILE_APP_MATERIALS) |
| Measure switch | its own box between the meters and the list | inside the Phone island, under the meters; below 380 a `Sort by` menu button in the same place | a control lives in an island |
| Meter and measure order | meters CPU, GPU, Memory; switch CPU, Memory, GPU, Battery | CPU, Memory, GPU, Battery everywhere | one order |
| Numbers | small accent `%` after the digits | the `%` is part of the number | one number style |
| Desk graph column | four islands, readings at 26 | one Phone island with hairlines, readings at 17 | BRIEF desk wireframe; the table leads |
| Core bars | eight wide accent blocks | one slim bar per core, one line per cluster, named beside it | they are a second-level readout |
| Detail sheet | four stat boxes, three more boxes | one panel with a hairline cross; panels use Settings' `panel` tokens (0.05, radius 10, inset 8) | second surface tier from the baseline |
| Battery share | `about 31%` in every cell | said once: header `Battery estimate`, the island's total `about 35%`, a small `about` in the sheet | text budget |
| Second lines | `Paused, still using 3% CPU` beside `2.7%`; `Android` under Android; `System service` under System | never repeat the value or the island's name; a service shows its unit | one signal per meaning |
| Table | bold names, `Sleeping` in full ink, sort chip beside sortable headers, 1,200 lp filter field, names 900 lp from values | regular names, resting state in secondary, no sort chip (plan.js), field capped at 420, table capped at 960 | Settings caps a page at 960 "so a row's value stays near its name" |
| Tree | hairlines through the guides; `pid 1 root 1 thread` | hairline starts at the name; `pid 1, root, 1 thread` | measured |
| Desk side sheet buttons | 48 high, full width | 36 high, as wide as their words, at the foot (pointer density only) | the stat numbers lead, not the button |
| Hades command | invented Proton path | the unit's real command from `data/snapshot.txt`; `Hades.exe` alone shows its name (its argv was not captured) | real content; it is also the true longest-command case |
| Panes | content showed above the top group, in the status strip | a pane starts at the top group's upper edge | MOBILE_APP_MATERIALS, Scrolling |
| Filter results | process rows always showed CPU beside app rows in another measure | they follow the measure (memory), or `–` where a process has no such number | mixed units in one column |

Held back in round 2: a bright edge on the fill (it cut through the second line and made small fills look like accent stripes); brand icons drawn by hand (they would be approximations; the tile is ready for real ones); a stronger fill (over 0.20 the second line drops under 4.5:1).

## Round 3: conformance to Denial's design documents (2026-12-16)

All seven documents were read; `CONFORMANCE.md` has every rule. `plan()` keeps its thresholds; it gained three inputs (`shell`, `footerH`, Tune `sheetTop`) and the tab bar no longer hides for the keyboard.

| Changed | From | To | Rule |
|---|---|---|---|
| Desk command row | one black group across the window | three floating groups: navigation, search (unfilled, 320 lp), actions | GLASS_UI_DESIGN_SKILL: groups with the window between them |
| Desk scrolling | content passed behind the group; a row showed over the table header | the sheet's viewport starts under the command row; the header sticks at its top | the contract's frame |
| Desk tab change, launch | panes slid; islands rose in | only the contents fade, 80 out and 80 in; nothing moves at launch | content-only transitions |
| Desk menus, Keys | black glass | opaque raised; a menu opened by a key opens at its control | menus and dialogs are opaque |
| Desk cards | floating shadow | no shadow (the side sheet, menus and dialogs keep one) | only navigation and commands float |
| Desk notices | chips for 1.8 s | a footer: errors stay, with Details, the action and Dismiss; closes under way show a moving line and seconds | errors belong at the bottom |
| Desk Processes | `Tree` and the count as chips | Tree is a toggle in the actions group; the count is in the table's footer line | related actions share one group |
| Desk empty states | left aligned, no action | centred, 360 lp; the empty filter has `Clear the filter` | empty state |
| Desk reveal gap | none | built, off by default (Tune, `?reveal=contract`): with transparency off it shows only canvas | see CONFORMANCE C1 |
| Phone top group | fixed | leaves with the list, comes back on any scroll back; fades what it holds | MOBILE_APP_MATERIALS: Scrolling top, Motion |
| Phone tab bar | hidden while typing; pill jumped | stays under the keys; pill slides 300 ms | Layout zones, Motion |
| Phone notices | up to 52 characters in a chip, 13 text | a short form of about 24 characters, 12 text | a chip is one short line |
| Phone touch targets | headers 28, segments 36, sheet rows 40 | 48 hit areas; sheet process rows 48 high | touch target 48 |
| Phone Back | one Back closed the keys and cleared the filter | two steps; BrowserBack and GoBack bound | Keyboard, Back |
| Row fill | SETTLE spring | phone: LIQUID_MOTION's level spring (300, 0.8), or at once with Liquid animations off | values are liquid |
| Swipe | hard stops | stretches past an end, one haptic pulse | the finger is direct |
| Strip cells | shadow on each | none in a run of three or more | islands in a run |

Held back in round 3: the liquid surface's slosh on row fills (about 20 fills change every second); a 216 lp navigation sidebar (a fourth column beside graphs, table and sheet); centring the table (rows would move each time the side sheet opens).

## Round 4: the measured spacing pass (2026-12-16)

Look only; `plan()` thresholds, behaviour, gestures, keys, Tune/Copy and live data are as approved (`plan()` changed one default: `fillStyle` became `shareMark`; 56 of 56 checks pass on aka). The full account is `SPACING.md`.

| Changed | From | To | Why |
|---|---|---|---|
| Share mark | a capsule at left 6, 4 from the row, radius 12, under the tile (and a staircase before it) | a 48 × 4 meter before the value, on the value's line, one x down the list; Tune keeps the content-box fill (tile edge to value edge, tile's top and bottom, radius 10) and a value-only form with one share bar | measured against the row's content box; `SPACING.md` 5 |
| Row | value centred in the row; text block 39.35 | name and value in one 20 line box; name 20 + 2 + second 18 = the 40 tile | paired elements share a line box |
| Edges | 0.5 borders (snapped to a device pixel, pushing contents 1.1) | inset shadows | measured offsets |
| Confirm | 16 / 12 insets, full-width buttons | Messages `dialog()`: 20 / 21 / 16, buttons at the end, 6 apart | baseline component |
| Desk groups | pad 7 / 15, segments 42, gap 27 | every control 44, 6 from every edge, radius 12; gap 24 | one scale |
| Phone island, sheets, graphs, Tune, card | 16 / 12 / 10 mixed, negative margins | `SPACING.md` 6 | one scale |
| Side sheet action | scrolled away with a long body | pinned to the sheet's foot | a primary action stays on the surface |
| Tiles | min(12, 0.3 × side) for services | 0.24 × side for every tile, the control fill mixed solid | one corner per column |
| Measured | 61 off-scale, 58 misaligned (unique, 23 views) | 0 and 0; 43 values from 14 baseline rules listed as exceptions | `spacing-measure.sh` |

## Round 5: the written guide (2026-12-16)

Simon's rule: Denial's documents win over denial-look, over the brief and over earlier rounds. `GUIDE.md` has every rule. The information model, gestures, keys, Tune and Copy, live data and the share mark Simon picked ("Meter by the value") stay.

| Changed | From | To | Rule |
|---|---|---|---|
| Unit | app units of 0.9 lp (`APP_ZOOM`) | lp: everything 11% larger | M:77 (C-6) |
| Phone zones | status 34, top group at 39 and 50 high, gutter 5.4, islands 10.8 from the edge and 9 apart, gesture 37 | status 48, top group at 56 and 56 high, gutter 8 everywhere, gesture 52 | M:82, M:95, M:118, M:124, M:246 |
| Phone top | title "Apps", ⌕, More in one group; landscape: tabs, meters, field, More | the tab's search bar and a round menu button; the bar becomes the field with Close while in use | M:119, M:180 |
| Phone tabs | bottom bar only for list shapes ≥ 560 high; else segments in the top | the anchored bar on every phone shape | M:121 |
| Corners | 18 / 12 / 10 / 9 / 3 units | phone 16.8, controls from their inset (12.8, 9.24, 6.24), minimum 4; desk 6 / 4 | M:85-86, G:240-277 |
| Edge and shadow | 0.5; y 4 blur 17 | 0.75; y 6 blur 24 | M:91-92, G:185-188 |
| Section names | 15 bold, sentence case | 12, accent, uppercase, inside the island | M:170-171 (over the no-all-caps skill rule) |
| Rows | 40 tile, 60 high, pad 12 | 46 avatar, 66 high, pad 16 (Messages) | M:98 |
| Phone menus | glass with the lift shadow, pad 6 | glass groups with the floating shadow, pad 4 | M:31-33 |
| Detail and confirm | full-bleed sheet; confirm 5.4 above the gesture zone | islands a gutter from the sides, on the tab bar | M:28-30, M:123, M:196 |
| Keyboard | the measure in the split keyboard's middle strip | nothing between the halves; layout from the height alone | I:70-78, M:135-138 |
| Desk navigation | a horizontal group in the top row | a 216 card at the left (below 800 a horizontal group above the commands) | G:287-308 |
| Desk sheet | under the commands by default | 36% down (160 to 280) by default; compact 32 | G:290-291, G:306-307 |
| Desk content | 960 cap, left aligned, no heading | 920, centred, inset 32 (24 under 560), padding 28 / 32, cards padding 20, page heading | G:297-300, G:352-356 |
| Desk accent | share meter, graph lines, core bars, captions in accent | neutral ink; accent for actions, selection, status | G:142 |
| Desk footer | padding 12 / 6 / 10 | notices 24 from the sides, 16 under each, pending 8 under the sheet; corner 4 | G:301-302, G:271 |
| Measured | — | 8,106 checks on 30 views: 0 off-guide, 0 misaligned (round 4 on the same script: 1,120 and 220) | `spacing-measure.sh` |

## Round 6: Simon's Denial design skill (2026-12-17)

Where docs and code differ, what upstream's apps do (today the code); the theme's tokens, never his values. `SKILL-ALIGN.md` has all 54 changed values with their sources. The information model, gestures, keys, Tune and Copy, live data, the share mark ("Meter by the value") and `?guides=1` stay.

| Changed | Round 5 | Round 6 | Source |
|---|---|---|---|
| Unit | 1 lp | 1.125 lp (APP_ZOOM 0.9 × apps scale 1.25); on the phone lp from output scale 2 | denial-look `app_zoom`, deniald `app_scale.rs`, asama `outputs.conf`, Markup DIRECTION |
| Phone zones | status 48, gutter 8, top at 56, gesture 52 | strip 34 lp (30.2 u), top at strip + 6, islands 12 from the sides and 10 apart, gesture 41.1 | denial-look `mobile`, Calls `top_area` |
| Corners, edge, shadow | 16.8 / 12.8 / 9.24 / 4; 0.75; y 6 blur 24 | 18 / 12 / 10 / 9 / 3; 0.5; y 4 blur 17 | `group_radius`, `control_radius`, Settings `panel`, `floating` |
| Rows and labels | 46 avatar, 66 rows, 12 accent uppercase labels | 40 tile, 60 rows, 15 bold sentence-case labels | Packages `parts.rs` |
| Detail and confirm | floating islands on the bars | modal sheets from the window's edge | `modal_sheet`, denial-apps AGENTS.md, Messages `confirm_sheet` |
| Desk | 216 card, command groups, reveal gap, 920 page, heading, 80 + 80 fade | Settings' 320 list, page ≤ 960 centred, no heading, fade 160 then rise | Settings `wide_layout`, arrival |
| Colours | literals | resolved from Simon's settings by denial-look's and the shell's rules | `look.js` |
| Quick tile and card | app colours | the shell's: `ShellAccentPalette` (black ink on the accent), `DashboardCard` | `shell_theme.dart`, `desktop_dashboard_controls.dart` |
| Swipe dead zone | 24 lp | 32 lp | `reference_shell_metrics.dart` |
| Measured | 0 off-guide (against the docs) | see `SKILL-ALIGN.md` section 7 | `spacing-measure.sh` |

## Known gaps

- Round 6's open points are in `SKILL-ALIGN.md` section 10: whether asama shows a status strip (`system_bar=hidden`), the phone browser's devicePixelRatio, and that the 405-lp frames now show a 360-unit window. Landscape rows at rest: `SKILL-ALIGN.md` section 8.
- Round 5's open points are in `GUIDE.md` section 3 ("Undecided"). The two that matter most: the dp scale (the guide says 1 dp = 225/160 lp, which would make every dp size 41% larger; the mock-up and the code take dp = lp), and landscape: the guide's zones leave 189 lp of list at 896 × 405, so 1.5 table rows show at rest.
- Round 3's open points are in `CONFORMANCE.md` section 10. The two that matter most: whether a denial-look app on asama really draws opaque and at 405 lp (asama's files say panel scale 2 and `apps.scale 1.25`; not verified on the screen), and whether the desk content starts under the commands (now) or 36% down (the contract).
- A narrow window on a desk still uses the phone's tab bar and chips. The footer's details are invented text.
- Only checked in headless Chromium on zao, not on the phone. The shots use the phone's own font files, so weights and widths should match; hinting on the phone's screen is not checked. Units assume Denial scale 3 (lp = CSS px × devicePixelRatio ÷ 3 on touch).
- The keyboard is a stand-in: no shift, symbols or swipe typing.
- On the phone the sheet body's native scroll may take a downward drag; the grab bar and head always drag.
- Pause / Continue / Hang up and priority changes are notices only; the Denial row's Force close ends nothing.
- The tiny shape's More menu is taller than the window and scrolls.
- Per-app GPU and the battery estimate are invented in the shape the brief describes; nothing here is measured.
