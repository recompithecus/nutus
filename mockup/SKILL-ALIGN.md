# asama process manager — aligned to Simon's Denial design skill (round 6, PROTOTYPE)

Rule (`~/.agents/skills/denial-design/SKILL.md`): where Denial's docs and code differ, follow what upstream's own apps do, which today is the code. Use the theme's tokens, never Simon's values. Round 5 (`GUIDE.md`) made the written docs win; that was wrong under this rule. Round 6 reverses every value that depended on that tie-break, and keeps the round 5 fixes that did not.

Page: `site/` (imports `?v=r6`). Round 5 is kept in `site/_r5/` and served at `/_r5/`. Round 4 is `site/_r4a/`.

## 1. Sources read (verified 2026-12-17)

| Source | Commit | How checked |
|---|---|---|
| denialwm/denial, `/tmp/denial-up` | `bff99b71668d78f6d4c0665a8b4d825640a3cf39` (main, "Merge pull request #426") | `git pull --ff-only`: already up to date; `git ls-remote origin` gives the same SHA for HEAD and main |
| denialwm/denial-apps, `/tmp/da` | `364d2bfbd21078c7417c3020be030fc55c8e23ca` (main, "packages: the search field's keys") | the same |
| Markup worked example, `~/code/sandbox/prototypes/markup-mock.git` | `abb9fa9` (HEAD) | `git show HEAD:DIRECTION.md` |
| Simon's theme | `data/settings-defaults.json` (mountainous origin/cairn) | also read on asama, read-only: `/etc/xdg/denial/settings.json` has the same `accentSource custom`, `customAccentColor 4291869951`, `transparencyMode off`, roundness 1.2 / 0.5, `apps.scale 1.25`; `~/.local/state/denial/outputs.conf` has `scale=DSI-1,2` and `system_bar=hidden` |

Read for the first time this round: denial `docs/SCALING.md`; `plugins/denial_desktop/lib/src/widgets/mobile_ui_metrics.dart`, `notification_card.dart`, `notification_card_controls.dart`; SDK `lib/src/theme/shell_theme.dart`, `tokens.dart`, `shell_color_scheme.dart`; `desktop_dashboard_controls.dart` (DashboardCard), `shade/quick_settings_tiles.dart`, `state/reference_shell_metrics.dart`; `AGENTS.md` in both repos; denial `CONTRIBUTING.md`; deniald `wayland_frontend/app_scale.rs`. Re-read in the apps: Settings `settings.rs` `wide_layout`, `home.rs`, `parts.rs`; Messages `confirm_sheet`, `dialog`, `list.rs`; Packages `parts.rs`, `chrome.rs`, `sheet.rs`, `packages.rs`; Calls `top_area`, `search_bar`, `round_group`, `menu`, `action_group`; Sensors `PAD`, `COLUMN`, captions; denial-look `lib.rs` and denial-look-gpui `lib.rs` in full.

## 2. What the newly read sources changed

| Source | Finding | Change in the mock-up |
|---|---|---|
| deniald `app_scale.rs` + `SCALING.md` + Markup `DIRECTION.md` §0 | An app's window is drawn at the apps scale: the client sees the screen `apps.scale` times smaller. denial-look lays out a tenth smaller again (`APP_ZOOM`). Simon's `apps.scale` is 1.25, so one app unit is 0.9 × 1.25 = **1.125 lp**. Markup uses the same 1.125. SCALING.md: coordinates stay logical; the output scale only maps lp to pixels | The app is laid out in app units and zoomed 1.125 (`units.js`; `?unit=` overrides). Rounds 1–4 used 0.9 (apps scale 1); round 5 used 1 |
| asama `outputs.conf` | The panel is 1216 × 2688 px at **scale 2** = 608 × 1344 lp, not 405 × 896 (scale 3) | On the phone the page maps lp = CSS px × devicePixelRatio ÷ 2 (`?scale=3` restores the old mapping). The ladder and the shots add 608 × 1344 and 1344 × 608 frames. The 405 × 896 frames stay as the brief asks |
| `reference_shell_metrics.dart:171` | `backGestureEdgeWidth = 32`: the shell's Back strip at each side | Tune `edgeDead` 24 → 32 lp (Markup's `EDGE_GUARD` is the same strip) |
| `shell_theme.dart` `ShellAccentPalette`, `_contrastForeground` | The shell keeps the seed as `primary`; `onPrimary` is black or white by contrast (black on #D0BCFF); subtle / outline / selection are the accent at 0.10 / 0.34 / 0.38 | The quick tile's on-state ink was `#381e72` (a Material tone the shell does not use); now black from `onPrimary` |
| `quick_settings_tiles.dart` | Tile radius `scaledRadius(cardRadius 20)` = 24; off: `tileOff` at the card opacity with a `hairlineSoft` border when transparency is off; text `panelText` over `textTertiary` | Tile drawn from these roles (`--sh-*` in `look.js`) |
| `desktop_dashboard_controls.dart` `DashboardCard` | The dashboard draws a plugin's card: `surfaceContainerLow` at the card opacity, radius `borderRadius(20)` = 24, `hairlineSoft` border, padding 16 | The desk card was an app island (raised, floating shadow); now the dashboard's own card |
| `mobile_ui_metrics.dart`, `notification_card.dart` | Notification metrics (margin 16, content inset 20, artwork 56, title 20, actions 48 at radius 12) and `mobileCardDecoration` (gradient `panelBackground` → `panelBackgroundBottom`, `hairline`) | Not used: the glanceable surfaces are a quick tile and a dashboard card, not a notification. Recorded for a future "busy app" banner |
| `tokens.dart` `ShellRadii` | panel = window 28, tile 24, chip 21; `panelRadius = 28 × windowRoundness` | Only the tile and card radii are used (above) |
| denial-apps `AGENTS.md`, "Dialogs and sheets" | Anything over a screen is a `modal_island` on a `modal_layer` (or `modal_sheet`), never a plain island | The detail and the confirm became modal sheets from the window's edge (round 5 had floating islands) |
| denial-apps `AGENTS.md`, "Performance" | Lists are virtual; render never computes | Already met (the process tree is virtual). No change |
| denial `AGENTS.md`, "Visual validation" | "The user does all visual validation … on the workstation or any remote Denial host" | Applies to Denial hosts. The shots here are of a static mock page in headless Chromium on zao, not of a Denial session; nothing was captured on asama |
| denial `CONTRIBUTING.md` | No pull requests; issues are the way to contribute, with what was measured | Section 6 is written as issue drafts. Filing is the parent's call |

## 3. Every value changed (round 5 → round 6)

Units are app units unless marked lp. "Source" is where the value now comes from.

### The phone

| # | Value | Source | Round 5 | Now |
|---|---|---|---|---|
| 1 | App unit | `denial_look::app_zoom` × deniald apps scale (theme `apps.scale` 1.25) | 1 lp | 1.125 lp |
| 2 | Phone output scale (device only) | asama `outputs.conf` | 3 | 2 |
| 3 | Status strip | system insets (gpui `under_status_bar`): the shell's 34 lp at the client scale | 48 | 30.2 (34 lp) |
| 4 | Gesture zone | `mobile::GESTURE_INSET` | 52 | 41.1 |
| 5 | Top group place | Calls `top_area`: `status_top + INSET`, `INSET` from the sides, 56 high | y 56, 8 in | y 36.2, 6 in |
| 6 | Search bar to menu button | Calls `top_area` gap `INSET` | 8 | 6 |
| 7 | First island under the top | `mobile::content_top` (`ISLAND_GAP`) | 8 | 10 |
| 8 | Islands from the window's sides | `mobile::CONTENT_EDGE` | 8 | 12 |
| 9 | Between islands | `mobile::ISLAND_GAP` | 8 | 10 |
| 10 | Last island clear of the bars / keys | `mobile::content_bottom` (+ `INSET`) | 8 | 6 |
| 11 | Tab bar | Packages `tab_bar`: 52 + `GESTURE_INSET`, `border_t(EDGE_WIDTH)` | 52 + 52, edge 0.75 | 52 + 41.1, edge 0.5 |
| 12 | Island and group radius | `Look::group_radius` = max(nested(24, 6), 0.7 × 24) | 16.8 | 18 |
| 13 | Control radius | denial-look-gpui `control_radius` = nested(18, `INSET`) | 12.8 / 9.24 by inset | 12 everywhere |
| 14 | Segment marker | Settings `segmented`: nested(12, `SEGMENT_GAP` 3) | 6.24 | 9 |
| 15 | Panel in a sheet, row focus ring | Settings `panel`: nested(18, `CARD_INSET` 8) | 9.24 / 16.8 | 10 |
| 16 | Minimum radius | `MIN_RADIUS` | 4 | 3 |
| 17 | Floating edge | `floating::EDGE_WIDTH` | 0.75 | 0.5 |
| 18 | Floating shadow | `floating::SHADOW_OFFSET_Y` / `SHADOW_BLUR` | y 6, blur 24 | y 4, blur 17 |
| 19 | Backdrop blur (token; opaque glass skips it) | `floating::BACKDROP_BLUR` | 40 | 28 |
| 20 | Section label | Packages `group_label` (closest analogue for a list; section 5) | 12, accent, uppercase, px 16, pt 11, pb 3 | 15 bold, foreground, sentence case, px 14, pt 12, pb 2 |
| 21 | List row | Packages `pressable`, `ROW_TILE`, `ROW_PAD`, `ROW_GAP` | 66 high, 46 avatar, pad 16 | 60 high, 40 tile, pad 12 |
| 22 | Touch table row | `mobile::TOUCH`, the tile that fits | 66, 46 avatar | 48, 32 tile |
| 23 | Detail | denial-look-gpui `modal_sheet` on `modal_layer` (AGENTS.md; Packages `Sheet`) | island 8 from the sides, on the bars | the window's full width from its bottom edge, top corners 18, padded `GESTURE_INSET`, at most 85% high |
| 24 | Confirm | Messages `confirm_sheet` + `dialog()` | island on the bars, 8 from the sides, padding 20 | modal sheet on the window's edge, full width, px 6 + 20, pt 21, pb 16 + 41.1 |
| 25 | Menus and the long-press group | Calls `menu` / `action_group` (p 4), `glass_group` | radius 16.8, items 12.8, shadow 24 | radius 18, items 12, shadow 17 |
| 26 | Menu and notice distance | `INSET` (Calls: the menu `INSET` under the top group) | 8 | 6 |
| 27 | Swipe dead zone | `reference_shell_metrics.dart` `backGestureEdgeWidth` | 24 lp | 32 lp |
| 28 | Graph islands on wide shapes | Sensors `COLUMN` 560, `items_center` | full width | at most 560, centred |
| 29 | Wide table in the phone layout | Settings `DETAIL_MAX_WIDTH` 960, `mx_auto` | full width | at most 960 (+ 2 × 12), centred |
| 30 | Side sheet on the phone | plan: no height rule needed with the code's zones | from 880 wide and 560 high | from 880 wide |

### The desk

| # | Value | Source | Round 5 | Now |
|---|---|---|---|---|
| 31 | Layout | Settings `wide_layout` (from 320 + 480) | a 216 navigation card 8 from the edges, floating command groups, a reveal gap | a 320 list at the left (top row: the search field and More; an island of view rows); the page beside it |
| 32 | Navigation rows | Settings `nav_row` / `page_row` beside a page | 44 items, 12 in, selection radius 4 | tile 33 on the control fill, 12 from the side, py 4, at least 57; selected: control fill and a 3-wide accent mark at 4; hairline from 59 |
| 33 | Search | Settings `home_top` beside a page | unfilled, in its own group, ≤ 320, 24 to the actions | filled field 40 high in the list's top row, Clear at its end while it holds text |
| 34 | Tree toggle | (actions group gone) | a toggle in the actions group | in More, and `t` |
| 35 | Reveal gap | no app has one | on: page at 280 | off; Tune "36% down (the docs)" keeps it |
| 36 | Page width | Settings `DETAIL_MAX_WIDTH` + `mx_auto` | 920, centred, inset 32 | at most 960, centred in the pane |
| 37 | Page padding and gaps | Settings `wide_scroll` (px / pt / gap `INSET`) | inset 32, top 28, bottom 32 | 6, 6, 6 |
| 38 | Page heading | Settings: "a page is named by its row of the list" | "Apps" 24 bold, summary under it | none (the row says the summary) |
| 39 | Card padding | Packages / Sensors values, as on the phone | 20 | 12 (rows), 16 (graphs) |
| 40 | Corners | denial-look, as on the phone | 6 / 4 / 4 / 4 from the window radius 14 | 18 / 12 / 10 / 9 |
| 41 | Card shadow | Settings uses `island()` (floating shadow) | none | the floating shadow |
| 42 | Data colour | Sensors draws readings in the accent | neutral ink | accent |
| 43 | Tab change | Settings arrival: `fading` OUT 160, then `rising` IN 240, rise 17, step 18 | fade 80 out, 80 in | fade out 160, islands rise in |
| 44 | Launch | Settings arrival `item` (LAUNCH) | no first-build motion | islands rise in, as on the phone |
| 45 | Under 800 wide | Settings' narrow window is its phone layout | inset horizontal navigation and command rows | the phone layout (tab bar, top group), the footer under it |
| 46 | Footer | the docs decide (no app has a lasting error); values round 4's | notices 24 from the sides, 16 under, radius 4 | 12 from the sides, 6 apart, 10 under, radius 18 |
| 47 | Side sheet | Settings pane padding `INSET` | 8 | 6 |
| 48 | Confirm | Settings `dialog_sheet`: on the window's edge, the page pane's width | island above the footer | sheet across the page pane |

### The theme

| # | Value | Source | Round 5 | Now |
|---|---|---|---|---|
| 49 | Every colour | `look.js` resolves Simon's settings by `Look::from_settings`: palette DARK; accent = `customAccentColor & 0xFFFFFF` (custom source); `on_accent = on(accent)`; `accent_text = readable_toward(accent, fg, canvas)`; opaque backing, island fill and glass with transparency off; group radius from roundness 1.2 | literals in CSS (`#d0bcff`, `#292825`, `#22211f` …) | CSS variables set by `applyLook()`; no theme literal in the stylesheets |
| 50 | Meter caption colour | the shell's top-bar caption: secondary 35% toward the accent | literal `#c2bacf` | derived |
| 51 | Quick tile, on | `ShellAccentPalette.primary` / `onPrimary` | `#d0bcff` with `#381e72` | accent with black |
| 52 | Quick tile, off | `tileOff` at card opacity 0.44, `hairlineSoft` border | `rgba(42, 47, 56, .96)`, no border | resolved |
| 53 | Dashboard card | `DashboardCard` | app raised, floating shadow, padding 16 / 4 | `surfaceContainerLow` at 0.44, `hairlineSoft`, radius 24, padding 16 |
| 54 | Tune: chosen option | Settings' segment marker (pressed fill) | looked unchosen (`.plain` overrode `.primary`) | the pressed fill; only Copy is filled with the accent |

Round 5 fixes kept and re-checked (they did not depend on the tie-break):

| Fix | Re-check |
|---|---|
| Row meters yield in narrow rows | Round 5 hid them under 340 of island. At 1.125 the 405-lp phone is 360 units, its island 336, so Simon's meter would vanish on the main view. Now under 300 (a 96 name still fits). The tree hides them under 420 of island (its guides take up to 82) |
| Landscape detail over the dimmed list | Kept: the modal sheet always rides over the dim. At 896 × 405 lp the window is 796 units wide, so the detail is the bottom sheet |
| Pinned action padding | Kept: the action stays on the sheet's foot over the body's 8 (crop `crops/crop-sheet-foot.png`) |
| Strip meters | Kept |
| No readouts island under 560 high | Kept: the code's zones leave even less list in landscape |
| Keyboard from its height only | Kept: `bottom_inset` and `content_bottom` take only the height |
| Tabs: the anchored bar on every phone shape | Kept: Packages and Calls show the bar on every shape; no app moves tabs into the top group |
| Search bar and round menu at the top | Kept: Calls does it |
| Empty state: one island with one action | Kept: Packages `notice()` |

## 4. Simon's decisions kept

"Meter by the value" share mark; the information model; gestures; keys; the Tune drawer with Copy; live seeded data and `window.seek`; `?guides=1` (now drawing the code's lines and sources).

## 5. Where the apps disagree with each other (closest analogue used)

| Value | Apps | Followed | Cost |
|---|---|---|---|
| Section label | Packages `group_label` 15 bold, foreground, sentence case; Messages `list.rs:244-248`, Settings `caption` (`parts.rs:359`), Sensors 12, `accent_text`, uppercase | Packages (list rows), and Simon's rule "no ALL-CAPS labels" | differs from three apps |
| Row tile | Packages `ROW_TILE` 40; Messages `ROW_AVATAR` 42; `mobile::AVATAR` 46 (a token no app list uses) | Packages | — |
| Top of a list tab | Calls: search bar + round menu; Packages Installed: title + buttons, Discover: a filled field in the group | Calls (a searchable list under tabs; the docs agree) | Packages' list tab looks different |
| Graph captions | Sensors: 12 `accent_text` uppercase | accent text, sentence case (Simon's rule) | — |
| Confirm | Messages `confirm_sheet` (modal sheet, the whole width); Settings `dialog_sheet` (the same on the edge) | Messages on the phone, Settings on a desk | — |

## 6. Docs against code and apps, for upstream issues

Each row is an issue draft: the doc says one thing, the code and its apps do another. The mock-up follows the apps.

| # | What | Docs | Code / apps |
|---|---|---|---|
| U-1 | Gutter | `MOBILE_APP_MATERIALS.md:82`: 8 | `INSET = 6.0` (`denial-look/src/lib.rs:376`), `CONTENT_EDGE 12`, `ISLAND_GAP 10` |
| U-2 | Group radius at interface 24 | M:85: max(4, I − 8, 0.7 I) = 16.8 | `group_radius` = 18 (`lib.rs:567`) |
| U-3 | Minimum radius | M:85, G:246: 4 | `MIN_RADIUS = 3.0` (`lib.rs:384`) |
| U-4 | Floating edge and shadow | M:91-92, G:185-188: 0.75; y 6 blur 24 | `EDGE_WIDTH 0.5`, `SHADOW_OFFSET_Y 4`, `SHADOW_BLUR 17` (`lib.rs:137-139`) |
| U-5 | Backdrop blur | M:93: 40 | `BACKDROP_BLUR 28` (`lib.rs:147`) |
| U-6 | Status strip and gesture zone | M:118, M:124, I:3, I:91: 48 and 52 lp | `STATUS_STRIP 34 / APP_ZOOM`, `GESTURE_INSET 37 / APP_ZOOM` (`lib.rs:271-274`) |
| U-7 | App zoom and units | M:77: lp, "1 dp is 225/160 lp, as dp() in Messages computes it" | every app calls `zoom_app` (`APP_ZOOM 0.9`); no `dp()` exists in denial-apps; Denial adds the apps scale (`app_scale.rs`) |
| U-8 | Row avatar | M:98: 46 | Messages 42 (`list.rs:29`), Packages 40 (`parts.rs:18`); `mobile::AVATAR 46` is used by no list |
| U-9 | Section label | M:171: 12, accent, uppercase | Messages, Settings, Sensors agree; Packages `group_label` 15 bold sentence case (`parts.rs:129`) — apps differ |
| U-10 | Confirmation place | M:123, M:196: an island on the bars | Messages `confirm_sheet` (`messages.rs:1980`): modal sheet on the window's edge, the whole width; Settings `dialog_sheet` the same |
| U-11 | First island and spacing | M:246: a gutter (8) | `content_top = GROUP_HEIGHT + ISLAND_GAP 10` (`lib.rs:315`) |
| U-12 | Keyboard bottom | M:146: max(kb + 8, 52) | `(keyboard + 6).max(41.1)` (`lib.rs:309`) |
| U-13 | Desk navigation | G:287: a 216 sidebar card 8 from the edges | Settings: a 320 list pane, no card (`settings.rs:83`, `wide_layout`). Round 5 said Settings has no sidebar; that was wrong |
| U-14 | Desk content width | G:298: 920, centred | Settings `DETAIL_MAX_WIDTH 960` (`settings.rs:87`), centred (`mx_auto`, `settings.rs:2215`). Round 2 said Settings left-aligns; that was wrong |
| U-15 | Desk content padding | G:297-300: inset 24/32, top 28, bottom 32, cards 20 | Settings `wide_scroll`: px, pt and gap `INSET` 6 |
| U-16 | Desk page heading | G:112, G:352-356 | Settings: none; "a page is named by its row of the list" |
| U-17 | Desk reveal gap | G:290-291: sheet at 36% (160–280); compact 32 (A:46-47 says 24) | no app has one |
| U-18 | Desk tab change and launch | G:327-336: contents fade 80 + 80; no first-build fade | Settings arrival: fade out 160, islands rise in 240; launch rise (`settings.rs:267-335`) |
| U-19 | Desk cards | G:121-128: opaque, no shadow | Settings pages use `island()` with the floating shadow (`denial-look-gpui/src/lib.rs:127`) |
| U-20 | Desk accent | G:142: accent for actions, selection, status only | Sensors draws its readings in the accent |
| U-21 | Desk corners | G:240-277: from the window radius 14 (groups 6, cards 4) | Settings uses `group_radius` 18 and `control_radius` 12, as on the phone |
| U-22 | Status strip and the apps scale (code only) | — | `STATUS_STRIP` is 34 lp only at apps scale 1; apps read the real inset from `system_insets`, which Smithay scales by the client scale (34 / 1.25). `GESTURE_INSET` is a constant 41.1 units, so at apps scale 1.25 it is 46 lp on the screen, not the shell's 37. Inferred from the code; not measured on a phone |

## 7. Measurement

`spacing-measure.sh after` → `shots/skill/report-after.txt` (raw `measure-after.jsonl`). Every check is tagged with its source kind: `token` (denial-look), `lib` (denial-look-gpui), `app` (the app, named), `shell` (the shell's dart file), `docs` (only the desk footer and desk menus, where no app shows one), `align` (a shared edge, line box or centre). The same script on round 5 (`before`, `site/_r5/`): **9,124 checks, 1,164 off-source (195 unique), 46 misaligned (6 unique)** — the doc values this round reverses.

```
after (site/, 35 views):  TOTAL checks 9026  off-source 0  misaligned 0   (unique 0 / 0)
sources met: token 684 checks from 18 sources · lib 1423 from 13 · app 2295 from 50 · shell 7 from 4 · docs 5 from 4 · align 4612 from 18
before (site/_r5/, same script): TOTAL checks 9124  off-source 1164  misaligned 46   (unique 195 / 6)
```

The `docs` checks are the desk menus (raised) and the footer (canvas, full width, notice place): the only places where no app shows the surface. Motion is sampled on the held clock: Packages' slide on the phone (SLIDE 300), Settings' fade-then-rise on a desk.

Exceptions: none. Tolerances: 0.5 unit for boxes; one CSS pixel where a glyph's place in its line box decides (Chrome rounds font metrics to whole CSS px) and at a scroll end (scrollTop is whole CSS px).

`plan.test.mjs` on aka (`/tmp/procmock-test`, `timeout 120 nix shell nixpkgs#nodejs -c node plan.test.mjs`): **66 of 66 passed**.

## 8. Landscape rows at rest

`rows-at-rest.sh`: app rows shown whole under the top group (and the table header), above the tab bar, with the page as it opens.

| Frame | Round 4 | Round 5 | Round 6 | Round 6 at `?unit=0.9` |
|---|---|---|---|---|
| 896 × 405 lp (the brief's landscape, scale 3) | 5 whole, 6 in view | 1 whole, 2 in view | 2 whole, 3 in view | 3 whole, 4 in view |
| 1344 × 608 lp (asama at its real scale 2) | 9 whole, 10 in view | 4 whole, 5 in view | 5 whole, 6 in view | 7 whole, 8 in view |

Round 4 had more because it put the tabs and the meters in the top group in landscape (the brief's `TAB_BAR_MIN_H`); no app does that, so round 6 keeps the tab bar. The top group still scrolls away with the list (+66 units).

## 9. Shots

`shots/skill/`: `before-<view>.png` (round 5, from `/_r5/`), `after-<view>.png`, `pair-<view>.png` (before | after), `guides-<view>.png`, `crops/crop-<part>.png`. 2x headless Chromium on zao, clock held at 20.7 s. Views: portrait apps, processes, graphs, detail, confirm, filter, More, Tune, scrolled; landscape apps, keys, detail, processes; desk apps, detail, processes, graphs, confirm, filter, More, Tune, scrolled, a 760 and a 420 desk window; narrow pane 324 × 900; tile and card; asama portrait and landscape at scale 2.

## 10. Open

- Whether asama shows a status strip at all: its `outputs.conf` says `system_bar=hidden`. The mock-up still draws the 34 lp strip; `?insets=0` removes it.
- The real phone browser's devicePixelRatio was not measured; the scale-2 mapping assumes it reports device pixels truly.
- The 405 × 896 frames now show a 360-unit window: the measure switch becomes "Sort by" (under 380) and meters lose their lines. At asama's real 608 lp the window is 540 units and shows the segments.
- Desk menus and the footer still follow the docs: no app shows a desk menu, a lasting error or a close under way.
- Touch feel, contrast on the panel and the phone's font hinting: not checkable here.
