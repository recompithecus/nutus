# asama process manager: design brief (PROTOTYPE track)

Author: direction. For: the design-engineer who builds the live HTML mock-up.
Status: direction for round 1. Every threshold here is a guess until Simon judges it on the phone.

## 0. Problem and direction

**Problem.** Simon's phone runs four worlds at once: Denial apps, Chromium web apps,
a Korri game session (Hades under proton, user `korri`) and the Droidloom Android
container (about 60 Android processes). htop shows 555 rows of truncated names
(`crime.securesms`, `gle.android.gms`). He needs to see what costs the phone now and
close it, by thumb on the phone and by keys on the desk.

**Direction.** A Denial app in product mode. It is calm islands on the warm canvas,
the way Packages and Settings are. Boldness goes into one place: each app row is
**filled from its leading edge like a quick-settings tile pours its liquid**. The
fill is the app's share of the whole phone for the chosen measure, so the list
draws its own bar chart without one extra mark. Graphs use the desktop top bar's
own meter (caption, sparkline, value), only larger. One `plan(w, h)` gives tabs and
rows on a phone, a sortable table with a graph column on the desk, and a strip in
a short pane.

**What must not be lost:** the honest state. A row leaves the list only when its
processes have exited, never when a gesture ends.

## 1. Mode and tokens (product mode)

Mode: **product**. denial-look is the voice. Copy these values. Do not invent others.
No Mobbin tool was available in this session; I add no new searches. References are
the seven in CONTEXT.md.

**Unit warning (verified, `denial-look/src/lib.rs` `APP_ZOOM = 0.9`).** Denial lays
apps out in their own units: 1 app unit = 0.9 screen lp. All tokens below are in
app units. A 405 lp wide screen is 450 app units wide. In the mock, render the app
at CSS `zoom: 0.9` on a container that is `viewport / 0.9` big, and give `plan` the
app-unit size.

### Palette: DARK (`libraries/denial-look/src/lib.rs`, `palette::DARK`)

| Role | Value | Use here |
|---|---|---|
| canvas | `#22211F` | window ground (Simon has `transparencyMode: "off"`, so the window is opaque canvas) |
| raised | `#2C2B29` | every island (opaque in an opaque window, `Look::island_fill`) |
| control | `#383734` | not used directly; controls are foreground at 0.08 |
| glass | `#000000` | glass groups at `group_alpha` = max(panel 1.0, floor 0.30) = **opaque black** (verified in code; check on his real Settings that this is what he sees) |
| foreground | `#F2F1EF` | names, values |
| secondary | `#BBB9B5` | second lines, units, column headers |
| separator | `#B5B2AB` at alpha 0x24 (0.141) | hairlines between rows, tree guides |
| error | `#FF8A80` | error text in chips, with the Alert icon |
| accent | **`#D0BCFF`** | Simon's `customAccentColor` 4291869951 (`data/settings-defaults.json`); also `DEFAULT_ACCENT` in lib.rs |
| on_accent | `on(#D0BCFF)` = `#292825` | text on an accent fill |
| DESTRUCTIVE | `#D2453B` | only the confirm button of Force close / End session / Stop service |
| floors | group 0.30, chip 0.50, shadow alpha 0.18, edge alpha 0.12, island edge 0 | `palette::DARK` |
| CONTROL_FILL / PRESSED_FILL / HOVER_FILL | 0.08 / 0.16 / 0.05 foreground | `lib.rs` consts |

### Radii: Simon's 1.2 interface scale (`lib.rs` `BASE_RADIUS 20`, `nested_radius`, `group_radius`)

| Token | Formula | Value |
|---|---|---|
| interface radius I | 20 × 1.2 | **24** |
| island and group radius | max(nested(24, INSET 6), 0.7 × 24) | **18** |
| control in an island | nested(18, 6) = max(12, 9.9, 3) | **12** |
| window radius | 20 × 0.5 | 10 (Denial draws it; the app rounds nothing with it) |
| chip | fully round | |
| MIN_RADIUS | | 3 |

### Space, size, type (`lib.rs` `mobile::*`, `INSET`; `apps/packages/src/packages/parts.rs`)

| Token | Value | Source |
|---|---|---|
| INSET (gutter) | 6 | `lib.rs` (MOBILE_APP_MATERIALS.md says 8; the code wins) |
| CONTENT_EDGE | 12 | `mobile::CONTENT_EDGE` |
| ISLAND_GAP | 10 | `mobile::ISLAND_GAP` |
| TOUCH | 48 | `mobile::TOUCH` |
| GROUP_HEIGHT (top group) | 56 | `mobile::GROUP_HEIGHT` |
| TAB_BAR | 52 | `mobile::TAB_BAR` |
| STATUS_STRIP / GESTURE_INSET | 34/0.9 = 37.8 / 37/0.9 = 41.1 | `mobile::*` (doc says 48/52; the code wins) |
| row: tile / pad / gap | 40 / 12 / 12; text starts at 64 | `parts.rs` `ROW_TILE`, `ROW_PAD`, `ROW_GAP`, `ROW_TEXT` |
| row vertical pad | 9 | `parts.rs` `pressable` |
| icon | 22 | `parts.rs` `ICON` |
| floating shadow | y 4, blur 17; lift y 7, blur 21, alpha 0.35 | `floating::*` |
| sparkline stroke | 1.5, round caps; fill accent 0.35 → 0 | top bar `_SparklinePainter`, `plugins/denial_top_bar/lib/src/desktop_system_bar_components.dart` |

| Type role | Size / weight | Source |
|---|---|---|
| top-group title, sheet title, notice title | 20 / SEMIBOLD | `chrome.rs:89`, `parts.rs:203` |
| island label (section inside island) | 15 / BOLD | `parts.rs` `group_label` |
| row name | 16 (GPUI default, inferred) / SEMIBOLD | `parts.rs` `two_lines` |
| row second line | 13 / regular, secondary | `two_lines` |
| chip, trailing note, column header | 12 | `mobile::CHIP_TEXT`, `parts.rs` `trailing` |
| big stat value (sheet tiles) | 26 / SEMIBOLD | `sensors.rs:320` |
| meter value | 17 / SEMIBOLD | `sensors.rs:581` |
| Family | Simon's `fontFamily` is "" → first installed of Noto Sans, Adwaita Sans, Inter, Cantarell, DejaVu Sans (`FALLBACK_FONTS`). Mock: `"Noto Sans", Inter, sans-serif`. All numbers `font-variant-numeric: tabular-nums`. Command lines only: the system monospace. |

### Motion (`lib.rs` `motion::*`, `spring.rs` `springs::*`; `durationScale` 1.0)

LAUNCH_DELAY 120, LAUNCH_STEP 45, LAUNCH 380, LAUNCH_RISE 18; OUT 160, IN 240,
IN_STEP 18, IN_RISE 17; SLIDE 300; GROUP_OUT 100, GROUP_IN_DELAY 140, GROUP_IN 140;
LIFT 120, DIM 160, DIM_ALPHA 0.28; CHIP_FADE 160; NOTICE 1800 (not scaled);
APPEAR 240 from 0.35 on ease_out_back; VANISH 150, VANISH_STEP 14; SHAKE 480 by 10;
PULSE floor 0.62, rate 1.7, lag 0.55. Curves: `decelerate` = cubic-bezier(0.2,0.8,0.2,1),
`ease_in` = cubic-bezier(0.42,0,1,1), ease-out cubic. Springs: GENTLE (360, 36),
SNAPPY (520, 44), SETTLE (380, 39), BOUNCY (460, 34). Denial's `panelTravel` 32.

## 2. Information model

### What an app row is

| Kind | How it is grouped (data source) | Row name from | Section |
|---|---|---|---|
| Window app | Denial's window → pid map (deniald logs `pid=902991`), then that pid's systemd scope or process subtree | desktop entry name (`Chromium`, `Forgerie` for `--app=` windows by page title) | Open apps |
| Korri game | one session id: `korri-game-<id>`, `korri-steam-host-<id>`, `korri-game-audio-<id>` units, plus the nested `sway` that holds the window | the game's name (`Hades`), from korrid | Open apps, with the word "Korri" |
| Android app | Droidloom container (parent `main` 824969), one row per package uid 10xxx | Android label (`Signal`), package `org.thoughtcrime.securesms` in detail. Never the kernel `comm` (truncated to 15 chars) | Open apps if it has a window, else Android |
| Android system | system_server, gms, surfaceflinger, media*, binder: one row | "Android system" | Android |
| Korri services | korrid, korri-shell, korri-inputd, …: one row | "Korri" | Background |
| Your services | user units without windows: syncthing, pipewire, forgerie, xdg portals | unit description, short | Background |
| System | root and system users: tailscaled, NetworkManager, steinerd, journald, kworkers | unit name, plain | System |

Denial's own processes (`deniald`, its Xwayland) are one row, "Denial", in System.
Section chips carry the section total for the current measure: `Android 2.9 GB`.

### The numbers (one unit each, everywhere)

| Measure | Unit shown | Source (inferred where marked) |
|---|---|---|
| CPU | % of the whole phone, 0–100 (Hades 203% of one core = **25%**). Detail adds "2.0 cores" | /proc stat deltas over the tick |
| Memory | GB, decimal, one decimal (PSS summed per group; RSS double-counts Chromium) | smaps_rollup |
| GPU | % busy share | DRM fdinfo `drm-engine-*` on msm (inferred); Android apps share Droidloom's |
| Battery | "about N%" of the drain since unplugged | an **estimate** from CPU time per cluster and GPU time; never measured per app on Linux |

Number format: ≥ 10 → integer; 1 to 10 → one decimal; above 0 and below 0.1 → `<0.1%`;
exactly 0 → `0%` in secondary; no sample yet → `–` (top bar rule); memory ≥ 1000 GB → `1.0 TB`.

### Encodings (one row per visual)

| Visual | Encodes | Word it keeps |
|---|---|---|
| Row fill: accent at 0.14 over the island, from the leading edge, full row height | this group's share of the whole phone for the current measure | the value at the row's end, `25%` / `2.4 GB` |
| Section chip | which world the rows belong to and its total | `Android 2.9 GB` |
| App tile (40, control radius 12) | identity: app icon; Android tile carries the Android glyph at 14 in its corner; Korri carries Gamepad | the name beside it |
| Meter (caption, sparkline, value) | last 90 s of whole-phone CPU / GPU / memory, newest at right | `CPU 38%` |
| Core bars (desk graphs) | each core's load now; two clusters apart | `6 cores, 3.6 GHz` / `2 cores, 4.6 GHz` |
| Memory bar: apps / cache / free in foreground 0.9 / 0.35 / 0 | how RAM is spent | `11.8 of 23.8 GB used` |
| Swap line (2 lp) | zram in use | `Swap 0 of 11.9 GB` |
| Sort arrow in a column header (desk) | the sort column and direction | the header word |
| Tree guide: separator hairline, 12 lp per level | parent → child | the child name |
| Icon + word on the second line | a Denial fact (below) | always the word |

### Denial facts and where they show

| Fact | What it is (verified source) | Row second line | Detail | Desk table |
|---|---|---|---|---|
| **Paused** (CONTEXT says "frozen") | A minimized window **on the phone** gets no frame callbacks (`deniald/wayland_frontend/minimized.rs`). The process still runs | `Paused in background` (Hold icon). If it still uses ≥ 1% CPU: `Paused, still using 4% CPU` | why, and since when | State column `Paused` |
| **Keeps the screen on** | an idle inhibitor on a visible surface (`idle_inhibit.rs`), or a logind block inhibitor | `Keeps the screen on` (Display icon) | which surface, since when | State column |
| Delays sleep | logind delay inhibitor (NetworkManager, ModemManager, rtkit, deniald) | not on the row | `Delays sleep: turns off networks first` | no |
| **CPU floor** | deniald raises the uclamp floor of the focused fullscreen game's frame threads (`cpu_scheduling::game_floors`, `frame_timeline.rs`) | `Game, Denial keeps its CPU up` (Gamepad icon) | `Frame threads at least 75% of a big core while it has focus` | State column `CPU floor` |
| Runs as another user | owner is not simon (korri, root, 10xxx) | no | `Runs as korri` + Lock icon on Force close | User column |

Order of facts on one second line when several apply: Keeps the screen on, CPU floor,
Paused. Only the first shows; the detail shows all.

## 3. `plan(w, h)`: thresholds and shapes

Inputs: window size in app units. A second input `pointer` (touch or mouse) sets
only density (row 60 touch, 30 pointer). Structure comes from `w` and `h` only.
Keyboard: `plan` takes the keyboard's rectangles and plans in what stays visible.

| Constant | Value | Decides |
|---|---|---|
| `LENS_SEGMENT_MIN_W` | 380 | measure switch as 4 segments; below, one `Sort by CPU` chip with a menu |
| `TABLE_MIN_W` | 720 | columns (all four measures at once) instead of one measure per row |
| `SIDE_SHEET_MIN_W` | 880 (= 480 table + 400 sheet) | detail as a side sheet; below, a bottom sheet |
| `TAB_BAR_MIN_H` | 560 | tabs in the anchored bottom bar; below, as segments in the top group |
| `GRAPHS_INLINE_W` / `_H` | 1100 / 600 | graphs as a 340 column beside the table; the Graphs tab reflows away |
| `STRIP_MAX_H` | 260 (with w ≥ 600) | strip: meters plus the top 5 groups side by side |
| `TINY_MAX` | 240 on either axis | one readout (top consumer) and More |
| `KEYS_BAND_MIN_H` | 160 | with keys up, rows over the keys; below, results in columns |

Shapes (screen lp → app units): phone portrait 405×862 → **450×958**; landscape
896×371 → **996×412**; desk 1440×900 → **1600×1000**; narrow-tall pane **360×1000**;
wide-short pane **1600×240**; landscape with split keys: full-width band about 200 lp → **222**, middle strip about 290 lp → **320** wide.

**Phone portrait 450×958: tabs at the bottom, one measure per row, bottom sheets**
```
┌──────────────────────────────────────────┐  status strip
│╭ Apps                      (⌕)  (⋯) ╮   │  top group 56
│╰─────────────────────────────────────╯   │
│╭──────────────────────────────────────╮  │
││ CPU ╱╲_╱‾╲ 38%  GPU _╱‾ 41%  Mem 50% ││  Phone island: 3 meters
│╰──────────────────────────────────────╯  │
│ [ CPU | Memory | GPU | Battery ]         │  measure segments (control fill)
│ (Open apps 31%)                          │  chip
│╭██████████▌[H] Hades             25% ╮   │  fill = share of phone
││           Game, Denial keeps its… │   │
││─────────────────────────────────── │   │
││██▌   [C] Forgerie               11% │   │
││          Chromium, 6 processes     │   │
││▌     [S] Signal                0.1% │   │
││          Paused in background      │   │
│╰─────────────────────────────────────╯   │
│ (Android 1%)  …rows…                     │
│══════════════════════════════════════════│  tab bar 52, anchored
│   [Apps]      Processes      Graphs      │
│              gesture zone                │
└──────────────────────────────────────────┘
```

**Phone landscape 996×412: tabs in the top group, table, side sheet**
```
┌───────────────────────────────────────────────────────────────────────────┐
│╭ [Apps|Processes|Graphs]  CPU 38% ╱╲_  Mem 50%  [⌕ Filter      ]  (⋯) ╮   │ top group 56
│ Name                         CPU▾   Memory   GPU   Battery   State        │ header 12
│╭█████████[H] Hades           25%    2.4 GB   61%   about 31% CPU floor  ╮ │ rows 48
││██▌      [C] Forgerie         11%    1.8 GB    4%  about 9%             │ │
││▌        [S] Signal          0.1%   0.46 GB    0%  <1%       Paused     │ │
│╰─────────────────────────────────────────────────────────────────────────╯ │
└───────────────────────────────────────────────────────────────────────────┘
 Detail opens as a 400 side sheet on the right (996 ≥ 880); the table keeps 590.
```

**Landscape, split keyboard up, filtering** (band 222 < 2 rows + group, so results go to columns)
```
┌───────────────────────────────────────────────────────────────────────────┐
│╭ (✕) [⌕ sig▌                               ]  12 of 555         ╮        │ top group: field
│╭ Signal      0.1% ╮╭ Signal (notifications) 0% ╮╭ signald  0% ╮           │ 3 columns × 2 rows
│╭ libsignal   0%   ╮╭ …                       ╮╭ …           ╮           │ (spend the width)
│┌────────keys────────┐  ╭ Sort by ────────╮  ┌────────keys────────┐       │
││ q w e r t          │  │ CPU    Memory   │  │          y u i o p │       │ middle strip 320:
││ a s d f g          │  │ GPU    Battery  │  │          h j k l   │       │ measure 2×2 + count
│└────────────────────┘  ╰─────────────────╯  └────────────────────┘       │
└───────────────────────────────────────────────────────────────────────────┘
```

**Desk 1600×1000 (pointer): graphs column, table, side sheet**
```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│╭ [Apps|Processes]   [⌕ Filter  (/)                 ]   Sort: CPU ▾   (⋯) ╮            │
│╭ Phone ───────────╮ Name                     CPU▾  Memory  GPU  Battery  State  User  │
││ CPU ╱╲_╱‾╲_ 38%  │ ██████[H] Hades           25%   2.4 GB  61%  about 31% CPU floor korri│
││ ▇▅▃▆▂▇ ▇█        │ ██▌   [C] Forgerie        11%   1.8 GB   4%  about 9%           simon│
││ 6 cores 3.6 GHz  │ ▌     [D] Denial         2.5%   0.27 GB  9%  about 3%           simon│
││ 2 cores 4.6 GHz  │ …                                                                  │
││ GPU ╱‾╲_ 41%     │                                       ╭ side sheet 400 ─────────╮  │
││ Memory ▓▓▓▒░ 50% │                                       │ Hades           (✕)     │  │
││ Swap 0 of 11.9   │                                       │ 25% CPU  2.4 GB  …      │  │
││ Battery 64% 3.1 W│                                       ╰─────────────────────────╯  │
│╰──────────────────╯ 555 processes, 2,789 threads, load 2.93 2.85 1.86                 │ footer readout
└────────────────────────────────────────────────────────────────────────────────────────┘
```

**Narrow-tall pane 360×1000**: the portrait shape. 360 < 380, so the measure
segments become one chip `Sort by CPU ▾` beside the first section chip. Bottom tab bar
stays (h ≥ 560). Detail is a bottom sheet.

**Wide-short pane 1600×240: the strip**
```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ CPU ╱╲_ 38%  GPU ╱‾ 41%  Mem 50% │╭█[H] Hades 25%╮╭▌[C] Forgerie 11%╮╭[D] Denial 2.5%╮ … (⌕)(⋯)│
└────────────────────────────────────────────────────────────────────────────────────────┘
```
Tap a cell: the detail opens as a sheet at window level (rule 8), not clipped by the pane.

### Inline / reflow / overflow per control

| Control | Portrait 450 | Landscape 996 | Split keys | Desk 1600 | Narrow 360 | Strip 1600×240 | Tiny |
|---|---|---|---|---|---|---|---|
| Tabs Apps/Processes/Graphs | bottom bar | top-group segments | hidden while typing; Back ends the field first | Apps/Processes segments; Graphs is the inline column | bottom bar | More → "Processes", "Graphs" | More |
| Filter | top group (⌕), pull-down | field inline | the field | field inline, `/` | (⌕) | (⌕) | More |
| Measure / sort | 4 segments | column headers | 2×2 in middle strip | headers + `Sort ▾` | `Sort by` chip menu | More → Sort by | More |
| Close | swipe, long-press, sheet | long-press, sheet | long-press on a result | `Delete`, context menu, sheet | same as portrait | context menu | More → Close top app |
| Force close | sheet, long-press | sheet, long-press | long-press | `Shift+Delete`, `F9`, sheet | sheet | context menu | More |
| Details | tap row | tap row | tap result | `Enter`, double-click | tap | tap cell | tap readout |
| Columns choice | n/a (one measure) | More → Columns | n/a | More → Columns | n/a | n/a | n/a |
| Show idle processes | More | More | n/a | More, `H` | More | More | More |
| Tree on/off, nice, signal | Processes tab, sheet | same | n/a | `t`, `F7`/`F8`, `F9` | same | More → Processes | More |
| Keys list | n/a | More → Keys | n/a | `?`, More → Keys | n/a | More | More |

Table columns yield in this order (last goes first): User, State, Battery, GPU, Memory.
CPU and Name never leave. A hidden column stays in More → Columns and in the detail.

## 4. Screens to mock

| Screen | Lands first | Then | Then | Quiet | One primary action |
|---|---|---|---|---|---|
| Apps (portrait) | the top row's fill and value (`Hades 25%`) | the next two rows' fills | the Phone island's CPU meter | section chips, second lines, tab bar | tap a row → Details (no filled button on the list) |
| Process tree | the selected or top process and its CPU | its parent chain (guides) | the count chip `555 processes` | pid, user, nice in secondary | tap → Details |
| Detail sheet | name and the 2×2 stat tiles | the CPU sparkline for this app | the Denial facts lines | process list, command line | **Close** (accent fill); Force close is a plain button under it |
| Force close confirm | title `Force close Hades?` | consequence line | `Runs as korri` line with Lock | Cancel | **Force close** (DESTRUCTIVE fill) |
| Sort and filter | the field with the caret | the result count `12 of 555` | best match first | the measure switch | none filled; Enter opens the best match |
| Graphs | the CPU meter (large sparkline, value) | the core bars, two clusters | Memory bar, then GPU, Battery | temperatures, swap | none (it is a readout) |
| Quick tile (phone) | title `Hades 25%` | subtitle `CPU 38%  Memory 50%` | | icon | tap opens the app on Apps |
| Dashboard card (desk) | the three meters | top 3 rows with fills | | the footer line | tap a row opens its detail |

Screen notes:

- **Apps.** One island per section, rows inside (Packages `pressable` rows). Section
  name is a chip on the canvas above the island (Settings style), sentence case.
  `Open apps` first, then `Android`, `Background`, `System`. Background and System
  start collapsed to their top 3 rows plus a row `Show 41 more`.
- **Process tree.** Same islands. Row: guide, name (from cmdline, not comm), second
  line `pid 903941  korri  44 threads`; value at the end is CPU. Depth past 5 levels
  draws 5 guides and a `+3` mark; the detail shows the full chain.
- **Detail sheet.** Phone: `modal_sheet` from the bottom, max 85% of h, dim 0.28. Desk
  and landscape: a 400 side sheet that does not dim the table (keys keep working).
  Content: tile + name + kind (`Korri game`); 2×2 stat tiles (`25%` / `2.0 cores`,
  `2.4 GB`, `61%`, `about 31%`); 90 s sparkline; Denial facts lines; `Processes (9)`
  island; `Command` island (monospace, 3 lines, `Show all`, `Copy`); actions.
- **Force close confirm.** Denial's confirmation shape (MOBILE_APP_MATERIALS.md
  "Confirmations"): an island dialog above the gesture zone, rest dimmed. Not a centered
  modal. On desk, the same island anchored to the bottom of the side sheet.
- **Graphs.** Phone tab: one island per meter, each meter the top bar's module at
  2.5× (caption 12 accent text, sparkline full width × 64, value 26). Desk: the
  340 column.
- **Quick tile.** The SDK's `QuickTileState` holds only icon, title, subtitle, active,
  enabled, busy (`denial_flutter_sdk/lib/dashboard.dart`). So the tile is text: wide
  span, icon `Gauge`-like (use Progress), title = top consumer, subtitle = phone totals.
  `active` = some app above 50% CPU for 30 s. **Dashboard card** (`ShellDashboardCard`
  builds any widget): meters + top 3 rows + `Open Processes`.

## 5. Interaction

**Phone gestures**

| Gesture | Where | Result |
|---|---|---|
| Tap | row | Detail sheet |
| Swipe left | row; start ≥ 24 from either side edge (the shell's Back zone) | row follows 1:1; past **35%** of row width a `Close` action shows behind it; release past **70%** sends Close (polite) for ordinary apps. For games, Denial and System rows, a full swipe stops at the reveal (BOUNCY back); the button must be tapped |
| After Close | row | row stays, dimmed to 0.5, second line `Closing…`. It leaves when every pid has exited. After **5 s**: second line `Not closing` and an inline `Force close` button |
| Long-press 400 ms | row | the row lifts, rest dims, action group under it: `Details`, `Close`, `Force close`, `Show processes` |
| Pull down 64 | list at top | opens the filter field and the keyboard |
| Swipe down | sheet | closes it |
| Back / Escape | anywhere | closes the innermost: dialog, sheet, long-press, filter, tab → Apps, window |

No swipe right. No pull to refresh: the data is live.

**Order stability.** Rows re-sort every **3 s**, never while a finger is down, and not
for **2 s** after a scroll, a key press or a sheet close. The row under focus or under
a finger keeps its place.

**Desk keys (htop-like)**

| Key | Does |
|---|---|
| ↑ ↓, `j` `k`, PgUp PgDn, Home End | move the focus row |
| Enter | open the side sheet; Enter again on a process row in it opens that process |
| `/`, F3, F4, Ctrl+F | filter field; Escape clears and returns focus to the row |
| `>` `<`, F6 | next / previous sort column; F6 opens the sort menu |
| `t`, F5 | tree on/off (Processes) |
| Tab / Shift+Tab | Apps ↔ Processes |
| Delete | Close (polite) the focused row, no confirm |
| Shift+Delete, F9, `K` | Force close confirm. F9 opens the signal menu (Close, Force close, Pause, Continue, Hang up, other) |
| F7 / F8 | priority up / down (nice −1 / +1); lowering nice below 0 asks Polkit |
| Space | mark a row (htop tag); actions apply to all marked |
| `H` | show or hide idle processes |
| `?` | keys sheet |
| Escape | innermost first, as Back |

`k` stays "move up" (vim), so kill is capital `K`, not htop's `k`. This is a deliberate break from htop.

**Focus.** Desk: a 2 lp accent ring, 2 lp offset, on the focus row; the row gets HOVER_FILL
under the pointer, PRESSED_FILL on press. Opening a sheet moves focus into it; closing
returns it to the same pid's row, scrolled into view. In the confirm, focus starts on
**Cancel**; Enter never confirms a destructive action unless Force close has focus.
Phone: no focus ring until a hardware key is pressed.

## 6. Motion spec (for DIRECTION.md)

| Element | Kind | Trigger | Property | From → to | Start | Duration | Easing |
|---|---|---|---|---|---|---|---|
| Islands | structural | launch | y, opacity | +18, 0 → 0, 1 | 120 + 45·i | 380 | ease-out cubic |
| Top group | structural | launch | opacity | 0 → 1 | 0 | 160 | ease-out cubic |
| Row fill width | data | tick (1 s) | width | old share → new | 0 | spring SETTLE | critically damped |
| Rows | structural | re-sort (3 s) | y | old slot → new slot | 0 | 300 | decelerate |
| Swipe | focus travel | finger | x | follows 1:1 | 0 | – | – |
| Swipe return | focus travel | release under 70% | x | → 0 | 0 | spring BOUNCY | spring |
| Row closing | structural | exit confirmed | height, opacity | full → 0 | 0 | 150 | ease_in; rows below close up 240 decelerate |
| Long-press lift | focus travel | 400 ms hold | scale, shadow | 1 → 1.03, floating → lift | 0 | 120 | ease-out cubic |
| Dim | structural | long-press, sheet, dialog | black alpha | 0 → 0.28 | 0 | 160 | ease-out cubic |
| Action group | structural | long-press | opacity | 0 → 1 | 140 | 140 | ease-out cubic |
| Bottom sheet | structural | tap row | y | off-screen → rest | 0 | 300 | decelerate |
| Sheet out | structural | Back, swipe | y | rest → off | 0 | 160 | ease_in |
| Side sheet | structural | Enter / tap | x, opacity | +32, 0 → 0, 1 | 0 | 240 | decelerate |
| Confirm island | structural | Force close | y, opacity | +17, 0 → 0, 1 | 0 | 240 | decelerate |
| Refusal | focus travel | Polkit failed, kill failed | x | ±10, 3 swings | 0 | 480 | `motion::shake` |
| Tabs | structural | tab change | x | side by side | 0 | 300 | decelerate |
| Filter results | structural | each typed key | opacity | out 100, in 140 | 140 | 140 | ease-out cubic |
| Closing wait | idle | Closing… state | dot scale | pulse 0.62 ↔ 1 | 0 | loop 1.18 s (1.7 half-turns/s) | `motion::pulse` |
| Notice chip | structural | `Hades closed` | opacity | 0 → 1 → 0 | 0 | 160 in, 1800 hold, 160 out | ease-out cubic |
| Sparkline | data | tick | path | step one sample left | 0 | 0 | none (as the top bar) |

Reduced motion (`durationScale` 0): every tween and spring ends on its first frame;
the pulse holds at full size. `window.seek(t)` drives all of it, data included.

## 7. Held back

| Considered | Why it stays out |
|---|---|
| htop's F-key footer bar | ten labels always on screen; keys live in menus beside their labels and in `?` |
| A sparkline on every row | 20 lines moving every second is noise; one sparkline per app, in its detail |
| Rolling numbers in rows | the top bar animates its one value; 50 rolling values on a list is noise. Meters only |
| Per-core rainbow, btop gradients, red/amber heat | colour without meaning; accent is the only data colour |
| Temperature colour ramp | temperature is a number in Graphs |
| Battery share on every row | it is an estimate; it shows under the Battery measure and in the detail, with "about" |
| Uppercase accent section labels (MOBILE_APP_MATERIALS.md) | Simon's rule: no all-caps. Chips in sentence case, as Settings does |
| Liquid level on the quick tile | `QuickTileState` has no level. Mock it only behind a Tune toggle labelled "Needs an SDK change" |
| Network and disk graphs | not in the captured data; round 2 if Simon asks |
| Swipe right (pin, priority) | one swipe direction, one meaning |
| Glow or pulse on the top consumer | the fill already ranks it |
| "Killed" toast | one notice chip, `Hades closed`, 1.8 s |

## 8. Stress set

| Case | What the UI does |
|---|---|
| Loading (first second) | islands with names, values `–`, fills empty; meters empty (top bar rule: no value, not 0) |
| Error: no access to /proc of other users | those rows show with `–` values and the second line `Hidden by the system`; no crash |
| 0 apps in Open apps | one notice island: `No apps are open`, body `Background services still run. They are below.` |
| 1 app | one row; its fill is the only fill |
| Many: 555 processes, 400 in one tree | virtual list (`island_list`, overdraw 400); a cut-off row at the bottom edge; desk scrollbar 3 lp |
| Long name with breaks | `Chromium renderer for Forgerie` truncates with an ellipsis; full in the detail |
| One long word | `org.thoughtcrime.securesms` in detail wraps anywhere (`overflow-wrap: anywhere`); row shows `Signal` |
| Longest command line | Hades: `/home/korri/.local/share/Steam/steamapps/common/Proton - Experimental/proton waitforexitandrun /home/korri/.local/share/Steam/steamapps/common/Hades/x64/Hades.exe -vulkan` in a monospace island, 3 lines, `Show all`, `Copy` |
| Zero values | `0%` in secondary, no fill |
| Huge values | Hades 25% (203% of a core); `system_server` 236 threads; `gms` 0.69 GB; memory column fits `23.8 GB` |
| Mixed in one view | 25% / 0% / `<0.1%` / `–` side by side in the desk table (mock row 4–7) |
| Refuses to die (state D) | after Force close: `Still stopping. It waits on the kernel.` chip; row stays dimmed |
| Zombie | `Ended. steam.exe has not collected it yet.`; Force close is not offered; `Show parent` is |
| Restarts itself | tailscaled after Stop: chip `tailscaled started again. systemd restarts it.` and `Stop service` in detail |
| Another user (korri, root) | confirm adds `It runs as korri. Denial asks for your password first.` with Lock; Force close → Denial's Polkit sheet (from the bottom on the phone) → result |
| Polkit cancelled or wrong | confirm shakes; error chip `Not closed. The password was not accepted.` |
| Closing Denial | Close and Force close not offered on the Denial row; Processes → signal menu keeps it, with confirm `This ends your session and closes every app.` |
| Paused but busy | `Paused, still using 4% CPU` |

## 9. Tune (Copy as JSON, house pattern from `/tmp/split-osk-mock/tune.js`)

| Key | Label | Range | Default |
|---|---|---|---|
| `tickMs` | Update every | 500–3000 ms | 1000 |
| `resortMs` | Re-sort every | 1000–10000 ms | 3000 |
| `holdMs` | Hold order after touch | 0–5000 ms | 2000 |
| `swipeReveal` | Show Close at | 20–60 % of row | 35 |
| `swipeCommit` | Close at | 50–90 % of row | 70 |
| `edgeDead` | Swipe dead zone at edges | 0–48 | 24 |
| `closeGraceMs` | Offer Force close after | 2000–15000 ms | 5000 |
| `fillAlpha` | Row fill strength | 0.06–0.30 | 0.14 |
| `fillScale` | Fill measures | share of phone / share of top row | share of phone |
| `rowTouch` | Phone row height | 48–72 | 60 |
| `rowPointer` | Desk row height | 24–40 | 30 |
| `sparkSeconds` | Graph length | 30–300 s | 90 |
| `tableMinW` | Columns from width | 560–960 | 720 |
| `graphsInlineW` | Graph column from width | 960–1400 | 1100 |
| `tileLevel` | Tile shows load as liquid (needs an SDK change) | on / off | off |

## 10. Text budget (words visible at rest, Latin script)

| Screen | Budget | Count method |
|---|---|---|
| Apps, portrait | ≤ 85 | top group 1, meters 6, segments 4, chips 4, 8 rows × ~7, tabs 3 |
| Apps, desk | ≤ 220 | header 9, column headers 7, 20 rows × ~8, graphs 20, footer 9 |
| Process tree, portrait | ≤ 95 | 10 rows × ~8, chip 2, top group 1, tabs 3 |
| Detail sheet | ≤ 60 | name 1, kind 2, tiles 8, facts 2 × 7, island labels 2, buttons 3 |
| Force close confirm | ≤ 30 | title 3, consequence ≤ 18, user line 10 if shown, buttons 3 |
| Filter, split keys | ≤ 30 | field, count 3, 6 results × 2, sort 5 |
| Quick tile | ≤ 7 | title 2, subtitle 4 |

## 11. Copy

| Where | String |
|---|---|
| Top group titles | `Apps` / `Processes` / `Graphs` |
| Tabs | `Apps`, `Processes`, `Graphs` |
| Measures | `CPU`, `Memory`, `GPU`, `Battery`; narrow chip `Sort by CPU` |
| Section chips | `Open apps 31%`, `Android 1%`, `Background 2%`, `System 3%` |
| Filter | placeholder `Filter apps and processes`; count `12 of 555`; empty `Nothing matches "sig". Try a pid or a user.` |
| Row second lines | `Game, Denial keeps its CPU up`; `Keeps the screen on`; `Paused in background`; `Paused, still using 4% CPU`; `Chromium, 6 processes`; `Android`; `Closing…`; `Not closing` |
| Swipe | `Close` |
| Long-press group | `Details`, `Close`, `Force close`, `Show processes` |
| Detail tiles | `CPU` `25%` `2.0 cores`; `Memory` `2.4 GB`; `GPU` `61%`; `Battery` `about 31%` `since unplugged` |
| Detail facts | `Denial keeps its frame threads at least 75% of a big core while it has focus.`; `Keeps the screen on while it is fullscreen.`; `Paused by Denial 12 min ago. It does not draw until you open it.`; `Delays sleep: turns off networks first.` |
| Detail islands | `Processes (9)`, `Command`, `Show all`, `Copy` |
| Detail actions | `Close` (primary) / `Force close` / Korri: `End game session` / service: `Stop service`, `Restart service` |
| Confirm, app | title `Force close Hades?`; body `Hades stops at once. Progress since its last save is lost. 9 processes end with it.`; buttons `Cancel`, `Force close` |
| Confirm, Korri session | `End the Hades session?` / `Korri stops the game, Steam and the game's audio. Progress since its last save is lost.` / `Cancel`, `End session` |
| Confirm, Android | `Force close Signal?` / `Signal stops at once. Messages arrive again when you open it.` |
| Confirm, other user | added line `It runs as korri. Denial asks for your password first.` |
| Confirm, Denial | `Force close Denial?` / `This ends your session and closes every app.` |
| Notices | `Hades closed`; `Not closed. The password was not accepted.`; `Still stopping. It waits on the kernel.`; `tailscaled started again. systemd restarts it.` |
| Empty | `No apps are open` / `Background services still run. They are below.` |
| Desk footer | `555 processes, 2,789 threads, load 2.93 2.85 1.86` |
| Graph captions | `CPU`, `6 cores, 3.6 GHz`, `2 cores, 4.6 GHz`, `GPU`, `Memory`, `11.8 of 23.8 GB used`, `Swap 0 of 11.9 GB`, `Battery`, `64%`, `3.1 W`, `About 5 h left` |
| Quick tile | title `Hades 25%`; subtitle `CPU 38%  Memory 50%`; idle `Nothing busy` |
| More menu | `Columns`, `Show idle processes`, `Tree`, `Keys`, `Tune` |

## 12. Where this changes the starting direction

| CONTEXT.md said | This brief | Reason |
|---|---|---|
| "Frozen" apps | **Paused** | Denial pauses minimized phone windows (no frame callbacks, `minimized.rs`); it is not a cgroup freeze, and the process can still use CPU. Use Denial's word, and flag the busy ones |
| Swipe-to-close | kept, but it sends **Close**, the row waits for the exit, games and system reveal only, 24 dead zone at the edges | an accidental swipe must not lose a save; the side edges are the shell's Back |
| CPU as htop shows it | % of the whole phone; cores in detail | 203% means nothing at a glance; shares add up to the phone |
| Battery share per app | an estimate, marked "about", not on rows by default | Linux has no per-app battery meter |
| Tile with top consumers | text tile; the graph card is the desk dashboard card | `QuickTileState` cannot draw |
| htop `k` kills | `K` / F9 / Shift+Delete | `j` `k` move; a lower-case kill next to navigation is a trap |
| Close a Korri game by pid | `End game session` through korrid | it stops Steam host and audio with it, cleanly |
| Section labels as Denial docs draw them (uppercase accent) | sentence-case chips | Simon's no-caps rule |
| Pull gesture (unspecified) | pull opens Filter | live data needs no refresh |
| Doc tokens (gutter 8, strips 48/52) | code tokens (6, 37.8/41.1) | the code is what Simon's apps render |

Open risk (inferred, unchecked): with transparency off, `glass_group` resolves to
opaque `#000000`. If his Settings top bar looks different on the phone, follow the
phone. Per-app GPU via fdinfo on msm is inferred, not measured on asama.
