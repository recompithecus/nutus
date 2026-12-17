# asama process manager — conformance to Denial's written guide (round 5, PROTOTYPE)

Rule (Simon, CONTEXT.md): the six documents in `/tmp/denial-up/docs` win over denial-look code, over BRIEF.md, over earlier rounds and over skill advice. Code values only where the guide is silent. Phone: `MOBILE_APP_MATERIALS.md` (M) and `MOBILE_APP_INSETS.md` (I). Desk: `GLASS_UI_DESIGN_SKILL.md` (G) and `APPLICATION_MATERIALS.md` (A). Also read: `LIQUID_MOTION.md` (L), `PHONE_AND_MONITOR.md` (P). A rule is cited as letter and line (M:82).

"Had" is round 4 (`site/_r4a/`, imports `?v=r4a`). "Now" is `site/` (`?v=r5`). Round 4 drew in app units of 0.9 lp (denial-look `APP_ZOOM`); its values are given in lp here, with the unit value in brackets where that helps.

Measured: `spacing-measure.sh after` → **8,106 checks on 30 views, 0 off-guide, 0 misaligned** (output in section 5). Round 4 under the same script: 1,120 off-guide on 191 unique rules, 220 misaligned.

## 1. Every guide rule that applies

### Units and the phone's zones

| # | Rule | Doc:line | Guide | Had | Now |
|---|---|---|---|---|---|
| U1 | All values are lp; no app zoom is named | M:77, G:281 | lp | app units = lp ÷ 0.9 (`APP_ZOOM`) | 1 unit = 1 lp. Text and every code-taken size are 11% larger on screen |
| U2 | dp tokens (touch 48, group 56, avatar 46, chip 12, tab bar 52) | M:77-78, M:94-99 | "1 dp is 225/160 lp" | dp = app unit | dp taken as lp. See section 3, U-1 |
| Z1 | Status strip at the top | M:118, I:3 | 48 | 34 (37.8 units) | 48 |
| Z2 | Gutter between islands, groups and the window edge | M:82 | 8 | top group 5.4 (`INSET` 6); islands 10.8 from the edge (`CONTENT_EDGE` 12), 9 apart (`ISLAND_GAP` 10) | 8 everywhere: top group, islands, detail island, menus, confirm, notices |
| Z3 | Top group: y and height | M:95, M:119 | y 56, 56 high | y 39.4, 50.4 high | y 56, 56 high |
| Z4 | First island a gutter under the top group | M:246 | 8 | 9 (`ISLAND_GAP` 10) | 8 (content top 120) |
| Z5 | Gesture zone at the bottom | M:124, I:91 | 52 | 37 (41.1 units) | 52 |
| Z6 | Tab bar: 52 of tabs over the gesture zone, anchored, full width, opaque raised, edge on top only, no radius, no shadow | M:121 | 52 + 52 | 46.8 + 37, edge 0.45 | 52 + 52, edge 0.75 |
| Z7 | A tabbed app's tabs are that bar (any phone shape) | M:121, M:204-208 | the bar | the bar only for list shapes h ≥ 560; landscape and tables put tabs as segments in the top group | the bar on every phone shape (`plan.js phonePlan`) |
| Z8 | On a tabbed app's tabs the top holds the tab's search bar (a glass group) and a round glass menu button; a tab without search only the button | M:119 | search bar + round button | portrait: a title group "Apps", search icon, More; landscape: tabs + meters + field + More in one group | Calls' search bar (glyph at 16, gap 10) and a 56 round group with a 48 More; Graphs shows only the button |
| Z9 | The search field takes the group's place while in use; Close ends it | M:119, M:180, M:157 | the group is the field | Back, a filled field and Clear inside the group | the search bar becomes the field (text, count, Close at its end) |
| Z10 | Content runs from the top group's upper edge, under the bars and keys; only the gutter clips it | M:120, M:239-243 | | met | met (pane at y 56) |
| Z11 | The last island a gutter clear of the bars | M:247 | 8 | 9 above the bar (none without a bar) | 8 |
| Z12 | Bottom zone: confirmations on the bars, else on the gesture zone | M:123, M:196 | on the bars | 5.4 above the gesture zone, under the tab bar's level | on the bars (104 in portrait) |
| Z13 | Readouts are islands; the top group holds back, title, actions | M:28-31, M:119 | | landscape put CPU and Memory meters in the top group | the Phone island; under 560 high it is left out (see 3, U-3) |
| Z14 | Scrolling top leaves with the list and comes back | M:209-213 | | met | met |

### Corners, edges, shadows, materials (transparency off)

| # | Rule | Doc:line | Guide | Had | Now |
|---|---|---|---|---|---|
| R1 | Interface radius I | M:84 | 20 × 1.2 = 24 | 24 units | 24 |
| R2 | Island and group radius max(4, I − 8, 0.7 I) | M:85 | 16.8 | 18 units (16.2 lp): nested(24, 6) | 16.8: islands, top groups, detail island, menus, action group, confirm, side island, Tune |
| R3 | Control radius max(4, R − inset, 0.55 R) | M:86 | from the real inset | 12 units for every control, 9 for the marker, 10 for panels | 12.8 at inset 4 (top-group buttons, menu items at p 4); 9.24 from inset 7.56 (buttons, fields, segment tracks, sheet panels, row Close); 6.24 for the marker 3 inside a 9.24 track; 16.8 for a row's focus ring at inset 0 |
| R4 | Minimum radius | M:85, G:246 | 4 | 3 (table header focus, core bars) | 4 |
| R5 | Floating edge | M:92, G:187-188 | 0.75 at foreground 0.12 | 0.5 | 0.75 on glass groups, chips, badges, the tab bar's top |
| R6 | Floating shadow | M:91, G:185-186 | y 6, blur 24, 0.18 | y 4, blur 17, 0.18 | y 6, blur 24, 0.18 on islands, groups, menus, dialogs, sheets |
| R7 | Backdrop blur | M:93 | radius 40 | not drawn (28 in code) | token kept (`--backdrop-blur: 20px` = 40 / 2 σ); not drawn: opaque panels skip it (A:174) |
| R8 | Opaque forms, transparency off | M:42-44, M:72-73, A:172-174 | window canvas; islands and tab bar opaque raised; groups and chips opaque black | met | met |
| R9 | Island edge only in the light appearance | M:42 | none in dark | none | none |
| R10 | Islands in a run of three or more drop the shadow | M:56-57 | | met (strip) | met |
| R11 | Controls get foreground 0.08 or nothing | M:58-60 | | met | met |
| R12 | Phone action menus and the long-press group are glass groups | M:31-33, M:187 | glass, floating shadow | glass, lift shadow, pad 6 | glass, floating shadow, edge 0.75, pad 4 (Calls) |
| R13 | Avatar in rows / in the top group | M:98 | 46 / 36 | 36 lp list (40 units), 28.8 table, 19.8 desk | 46 in every touch row (list and landscape table) and the detail head; desk rows keep 22 (M does not govern a desk). No avatar in this app's top group |
| R14 | A label of one island goes inside it; section name in accent text, uppercase, 12 | M:61-63, M:170-171 | 12, accent, uppercase | 15 bold sentence case, foreground | 12, accent, uppercase, inside the island (Messages: px 16, pt 11, pb 3, semibold → DejaVu Bold); results islands "APPS · 1", "PROCESSES · 12" (M:180-184) |
| R15 | Chip text 12 in the foreground colour | M:99, M:103 | 12, foreground | 10.8 lp | 12 |
| R16 | Errors in chips: error text and an icon, no red fill | M:64 | | met | met (checked) |
| R17 | Destructive fill only on a confirm button | M:65-66 | | met | met (checked on every view) |
| R18 | Touch target | M:94 | 48 | 43.2 lp | 48 |
| R19 | Keyboard gap / content bottom with keys | M:97, M:139-140, M:146 | 8; max(kb + 8, 52) | the last island 18 above the keys (20 units) | 8: the last island and the results end 8 above the keys |
| R20 | Hairline between rows starts after the avatar | M:173-174 | | met | met (74 in from the island) |
| R21 | Empty and blocking states: one island with one action | M:199-201 | | the empty filter state had no island | one island with "Clear the filter" |

### The keyboard

| # | Rule | Doc:line | Guide | Had | Now |
|---|---|---|---|---|---|
| K1 | The app is told only the keyboard's height | I:70-78, M:127-131 | height | the measure in the split keyboard's middle strip, from the halves' rectangles | nothing in the middle strip; rows or columns from the height alone (`keysPlan`); the split halves stay drawn for realism |
| K2 | Nothing hides, fades or moves out of the keys' way; the tab bar stays under them | M:121, M:135-138 | | met | met |
| K3 | With keys up the bottom inset is the keyboard alone | I:91-93 | | met | met |
| K4 | Results list downward from a top field, best match first | M:141-144 | | met | met, in labelled islands |
| K5 | Back: the keyboard first, then the field | M:148-163 | | met | met |

### Motion

| # | Rule | Doc:line | Guide | Had | Now |
|---|---|---|---|---|---|
| T1 | Launch: islands rise 18 and fade in, 120 + 45 per item, 380 | M:261 | | met | met |
| T2 | Long-press: lift 1.03, dim, group fades in; 120 lift, 160 dim | M:185-189, M:265 | | met | met |
| T3 | Between tabs: slide side by side 300, decelerate, nothing fading; the pill slides | M:266 | | met | met (checked on the held clock: both panes moving at 150, done at 310) |
| T4 | Glass groups stay and fade their contents | M:255-256 | | met | met (search bar ↔ field) |
| T5 | Values pour on the level spring (300, 0.8); springs, never durations | L:10-19, L:68 | | met | met |
| T6 | The finger is direct; rubber band 28 × (1 − 1/(1 + p/60)), one haptic pulse | L:24-29, L:79 | | met | met |
| T7 | Reduced motion and the Liquid switch settle at once | L:47-50, M:271-272 | | met | met |
| T8 | Desk tab change: contents fade 80 out, 80 in; the sheet stays; no first-build fade; what leaves takes no input; latest wins | G:327-336, A:53-59 | | met | met (checked: 0.13 at 40, input off; 0.88 at 120; 1 at 200) |

### The desk

| # | Rule | Doc:line | Guide | Had | Now |
|---|---|---|---|---|---|
| D1 | Navigation: a 216 card at the left on a desk, 8 from the edges, spanning both regions | G:109-111, G:287-288, A:28-29 | 216 at 8 | a horizontal navigation group in the top row | the card, 8 from top, side and bottom (or the footer) |
| D2 | Below 800: inset horizontal navigation, then the command groups, then content | G:304-308 | | (no rule) | `plan.js deskPlan`: a navigation row, then the commands row |
| D3 | Navigation items 44 min, 12 in; selection a subtle fill, corner max(4, 6 − 12) | G:132, G:272, G:293 | 44, 12, 4 | segments 44, marker 12 | 44 items 12 in, selection 4 |
| D4 | Top command area padding 8 on all sides | G:289, A:126 | 8 | groups 5.4 lp from the edge (`INSET` 6 units) | 8, starting 8 after the readable start (232) |
| D5 | Search group: unfilled field, at most 320, 24 to the actions; under the actions below 440 of command width | G:136, G:294-296, G:310-311 | 320, 24, 440 | 320, 24 units (21.6 lp); narrow: the field took the navigation's place | 320, 24; below 440 the search group takes its own row under the actions |
| D6 | The sheet starts at 36% of the height, 160 to 280; the gap is that less the command row, at least 56 | G:290-291, A:29-30 | 280 at 900 | built, off by default (Tune `commands`) | on by default: sheet at 280, gap 208 at 1440 × 900 (Tune keeps "Under the commands") |
| D7 | Compact reveal gap | G:306-307 | 32 | none | 32 (A says 24, section 3) |
| D8 | The whole sheet scrolls; at least one viewport tall; no fade | G:317-325, A:35-40 | | met | met |
| D9 | Readable content starts at sidebar + inset; content inset 24 under 560, else 32 | G:292, G:297 | 224; 32 | 10.8 (12 units) from the window | pane from 224, padding 32 (24 under 560) |
| D10 | Wide content centred: max(inset, (width − 920) / 2) | G:298 | 920 centred | 960 cap, left aligned (C15) | 920 centred; with the side sheet open it re-centres in what is left |
| D11 | Content padding top / bottom | G:299 | 28 / 32 | none | 28 / 32 |
| D12 | Ordinary content-card padding | G:300 | 20 | 10.8 (12 units) | 20: labels, rows (tile at 20), meters, graphs, results |
| D13 | Page headings belong to the sheet: semibold, headlineSmall, letter spacing −0.4, secondary copy | G:112, G:352-356 | | no heading (the navigation named the page) | "Apps", "Processes", "Graphs" at 24 / 32, bold, −0.4; the system summary under it in secondary at 14 / 22 (line height 1.57, G:355) |
| D14 | Corners from the window radius 14: groups and navigation 6, cards 4, selection 4, bottom notice 4 | G:240-277, A:110-134 | 6 / 4 / 4 / 4 | 18 / 12 (denial-look, C3) | 6 / 4 / 4 / 4; menus, dialogs, side sheet 6 (same derivation as the groups; the guide gives no number) |
| D15 | Glass for navigation and commands only; cards opaque raised, no shadow | G:121-133 | | met | met |
| D16 | Menus and dialogs opaque raised, anchored | G:127, G:139-141, A:81 | | met | met, no edge |
| D17 | Accent only for actions, selection and status | G:142 | | the share meter, graph lines, core bars and graph captions in accent | neutral ink (secondary) for every data mark on a desk; accent stays on the primary button, text actions, focus ring, progress line |
| D18 | Floating edge and shadow on navigation and commands | G:181-190 | 0.75; y 6 blur 24 | 0.5; y 4 blur 17 | 0.75; y 6 blur 24 |
| D19 | Errors at the bottom with details and dismiss; work under way as a moving line with real status and elapsed time | G:338-342, G:406-417, G:432-439 | | met | met |
| D20 | Footer: opaque canvas across the whole width (under the navigation too), at most half the body | G:344-348, A:48-52 | | met (no navigation then) | met; the navigation card ends 8 above it |
| D21 | Bottom notice padding 24 sides, 0 top, 16 bottom; pending group 24 / 8 / 16 | G:301-302 | | 12 / 6 / 10 | 24; pending 8 above; 16 under each notice |
| D22 | Empty state centred, 360 max, one action | G:358-362 | | met | met |
| D23 | Keep keyboard access, Ctrl+F, focus, tooltips | G:364-366 | | met | met |
| D24 | A field on a desk never opens the on-screen keyboard | P:31-32 | | met | met |

## 2. Where the guide is silent (code values used, each named)

The measurement names each of these as `silent: <source>` (section 5). Row: Messages `segment_row` (px 16, py 10, gap 12, name + 2 + second line), so a touch row is 10 + 46 + 10 = 66 (Tune `rowTouch`, was 60). Section label paddings: Messages list (pt 11, pb 3, px 16). Search bar: Calls `search_bar` (glyph at 16, gap 10, pr 4 with its button); round menu: Calls `round_group` (56, button 48). Menus: Calls (p 4, items px 12). Confirm: Messages `dialog()` (20 / 21 / 16, gap 7, buttons 6 apart). Sheet panels: Settings `panel` (8 in, text at 20). Segments: Settings (gap 3). Graphs: Sensors (PAD 16 on the phone; 20 on a desk by G:300). Desk group height 56 and controls 44 (G:312 says "do not hardcode a toolbar height"; denial-look `GROUP_HEIGHT` and G:293's 44 target). Pill 56 × 28 at 6: Packages `tab_bar`. Tiles 0.24 × side: Packages (M:45 avatars are bare, "own shape"). Lift shadow y 7 blur 21 at 0.35: denial-look `LIFT_SHADOW_*` (M:185 says only "deeper shadow"). Text sizes: Packages, Messages and Sensors. Data colour on the phone: accent (Sensors draws graphs in accent; M is silent; D17 is a desk rule).

## 3. Disagreements

### Round 3's 18 conflicts (CONFORMANCE.md section 8), now

| C | Round 3 followed | Now (guide) | Row |
|---|---|---|---|
| C1 reveal gap | off by default | on by default, 36% (160–280), in every mode | D6 |
| C2 reference program for a desk | contract for materials, denial-look for sizes | the contract for composition, sizes and corners | D1-D14 |
| C3 corners | denial-look 18 / 12 | phone M:85-86 (16.8, from the inset); desk G (6 / 4) | R2-R4, D14 |
| C4 gutter | 6 | 8 | Z2 |
| C5 minimum radius | 3 | 4 | R4 |
| C6 shadow, edge, blur | 17 / 4 / 0.5 / 28 | 24 / 6 / 0.75 / 40 (token) | R5-R7 |
| C7 status strip, gesture zone | 34 / 37 | 48 / 52 | Z1, Z5 |
| C8 compact reveal | none built | 32 (G) | D7, G-3 |
| C9 tab change | already the guide per shell | unchanged | T3, T8 |
| C10 first build | already the guide per shell | unchanged | T1, T8 |
| C11 section label | Packages 15 bold, sentence case | 12, accent, uppercase | R14 |
| C12 row tile | 40 | 46 | R13 |
| C13 phone search field | a filled field inside the group | the group becomes the field | Z9 |
| C14 menus | already the guide per shell | unchanged; phone menus now with the floating shadow | R12, D16 |
| C15 content width | 960, left aligned | 920, centred | D10 |
| C16 accent | accent share mark on a desk | neutral ink on a desk | D17 |
| C17 keyboard | split-keyboard middle strip | height only | K1 |
| C18 sidebar | none | 216 card, horizontal below 800 | D1-D3 |

### Guide against code (for upstream issues)

| # | What | Guide | Code | Mock-up follows |
|---|---|---|---|---|
| C-1 | Gutter. M:82 names denial-look `INSET` as the 8 | 8 (M:82, M:97) | `INSET = 6.0` (`denial-look/src/lib.rs:376`); `KEYBOARD_GAP = INSET` (lib.rs:280) | 8 |
| C-2 | Minimum radius | 4 (M:85, G:246, A:113) | `MIN_RADIUS = 3.0` (lib.rs:384) | 4 |
| C-3 | Floating shadow and edge | y 6, blur 24; edge 0.75 (M:91-92, G:185-188) | `SHADOW_OFFSET_Y 4`, `SHADOW_BLUR 17`, `EDGE_WIDTH 0.5` (lib.rs:137-139) | the guide |
| C-4 | Backdrop blur | radius 40 (M:93) | `BACKDROP_BLUR 28` (lib.rs:147) | the guide's token; not drawn (opaque) |
| C-5 | Status strip and gesture zone | 48 and 52 lp (M:118, M:124, I:3, I:91) | `STATUS_STRIP 34 / APP_ZOOM`, `GESTURE_INSET 37 / APP_ZOOM` (lib.rs:271-274) | 48 and 52 |
| C-6 | App zoom | none: values are lp (M:77) | `APP_ZOOM 0.9` (lib.rs:239): apps a tenth smaller | none |
| C-7 | Island and group radius at I 24 | max(4, 24 − 8, 16.8) = 16.8 (M:85) | `group_radius` = max(nested(24, INSET 6), 16.8) = 18 (lib.rs:567): follows from C-1 | 16.8 |
| C-8 | First island under the top group; island spacing; side edge | a gutter, 8 (M:82, M:246) | `content_top = GROUP_HEIGHT + ISLAND_GAP 10` (lib.rs:315); `ISLAND_GAP 10`, `CONTENT_EDGE 12` | 8 |
| C-9 | Bottom inset with keys | max(kb + 8, 52) (M:146) | `(keyboard + KEYBOARD_GAP 6).max(GESTURE_INSET 41.1)` (lib.rs:309) | the guide |
| C-10 | dp | "1 dp is 225/160 lp, as dp() in Messages computes it" (M:77-78) | no `dp()` exists in denial-apps (grep of apps/ and libraries/); `TOUCH 48`, `GROUP_HEIGHT 56`, `AVATAR 46`, `CHIP_TEXT 12` are app units | dp = lp (see U-1) |
| C-11 | Avatar in rows | 46 (M:98) | Messages `ROW_AVATAR 42` (`apps/messages/src/messages/list.rs:29`); Packages `ROW_TILE 40` | 46 |
| C-12 | Section label | 12, accent, uppercase (M:171) | Messages agrees (list.rs:244-248); Packages `group_label` 15 bold sentence case (`parts.rs:129`) | the guide |
| C-13 | Desk navigation | a 216 sidebar card (G:287) | Settings' GPUI wide layout has none (`settings.rs` `wide_layout`); no program uses `DenialApplicationFrame` | the guide |
| C-14 | Compact reveal gap | 32 (G:306-307) | 24 (`application_material.dart:271`, agreeing with A:46-47) | the guide's contract, G (see G-3) |
| C-15 | Desk window radius base | ShellTheme.windowRadius, 14 at the approved settings (G:249-250, G:266) | `ShellRadii.window = 28` × 0.5 = 14 (`tokens.dart:73`, `shell_theme.dart:214`); denial-look `BASE_RADIUS 20` × 0.5 = 10 (lib.rs) | 14 on a desk |

### Guide against guide, and what was followed

| # | What | One document | The other | Followed |
|---|---|---|---|---|
| G-1 | Window radius | M:83: 20 × roundness = 10 | G:249-250, G:266: ShellTheme.windowRadius, 14 | phone: M (the app rounds nothing with R, M:83); desk: G, 14 |
| G-2 | Nested corner rule | M:85-86: from the interface radius, floors 0.7 I and 0.55 R | G:245, A:112: max(4, R − d) from the window radius | phone M; desk G |
| G-3 | Compact reveal gap | G:306-307: 32 | A:46-47: 24 (and the SDK) | G: A says it implements G (A:6). Both are desk documents, so the rule does not decide; this is a choice (cost: differs from the SDK by 8) |
| G-4 | Bottom inset on the phone | M:124, I:91: gesture zone 52 | I:106-107: system inset bottom 24 for a self-managed surface | M: the app is not self-managed |
| G-5 | Menus | M:31-33: action menus are glass groups | G:127, G:139-141: popup menus opaque raised | phone M; desk G |
| G-6 | Search field | M:119: takes the top group's place | G:136: unfilled in its own group, which stays (G:323) | phone M; desk G |
| G-7 | Tab change | M:266: slide 300 | G:327-330: fade 80 + 80 | phone M; desk G |
| G-8 | Launch | M:261: islands rise | G:329-330: no first-build fade | phone M; desk G |
| G-9 | Notices | M:194-195: chips for 1.8 s | G:338-342: footer | phone M; desk G |
| G-10 | Accent | M:171, M:42: accent labels and primary actions | G:142: accent only for actions, selection, status | phone M; desk G (labels and data marks neutral) |
| G-11 | dp inside M | M:77-78: 1 dp = 225/160 lp | M:95: a 56 dp group starts at y 56 = 48 lp + 8 lp | dp = lp (U-1) |

### Undecided by the guide (choices made, each reversible)

| # | Open point | Choice | Cost |
|---|---|---|---|
| U-1 | The dp scale (G-11, C-10). With 225/160 a 48 dp target is 67.5 lp and a 12 dp chip 16.9 lp, larger than body text | dp = lp numerically, as the code does with app units | if 225/160 is meant, every dp size is 41% too small here |
| U-2 | Landscape. M has no landscape rule; its zones (48 + 8 + 56 + 8 above, 52 + 52 below) leave 189 lp of list at 896 × 405 | M literally; the top scrolls away (+64) | 1.5 table rows show at rest (round 4: 6) |
| U-3 | Under 560 high on the phone: readouts island and side island | no readouts island (Graphs has them); the detail is the bottom-zone island, not a 173-high side island (`C.SHORT_H`) | CPU, Memory, GPU totals are one tap away in landscape |
| U-4 | A detail view. M has screens, not sheets | an island from the top group's place to the bars, gutter at the sides, dimmed behind (M:28-30, M:123, M:196); its action pinned at its foot | not a full-bleed modal sheet as denial-look `modal_sheet` draws it |
| U-5 | Desk menu, dialog and side-sheet radius | max(4, 14 − 8) = 6, as the floating groups | a Material default would differ |
| U-6 | Desk group height and control size | 56 and 44 | G:312 wants the measured height; nothing measures a Flutter toolbar here |
| U-7 | Phone data colour | accent (Sensors) | if G:142 is meant for phones too, the meter and graphs go neutral |
| U-8 | Whether asama's lp matches the guide's 400 × 900 reference (I:5). asama's `/etc/denial/outputs.conf` says scale 2 (608 lp wide) | the mock-up keeps 405 × 896 | at scale 2 the true screen has 50% more room |
| U-9 | Keyboard motion over the shell's duration (I:88-89, M:268) | the stand-in appears at once | none for layout (only the bottom padding moves) |

## 4. What changed in the code

`plan.js`: rewritten around `G` (the guide's values) and two shells. Phone: tabs always in the anchored bar; top = search bar + round menu; zones 48 / 56 / 56 / 8 / 52; `barsTop`, `bottomZone`, `procRowH`; under 560 high no readouts island and no side island; keys from the height alone (no `sortIn`, no `midW`). Desk: `deskPlan` with the 216 navigation card from 800, compact rows below, search under the actions below 440, toolbar 72, reveal on by default (36%, 160–280, min 56; compact 32), content 920 centred with inset 24 / 32, footer under everything. Corner helpers `islandRadius`, `controlRadius`, `nestedRadius`. 68 of 68 checks pass on aka.
`style.css`, `sheets.css`, `desk.css`: tokens from the guide (section 1); `.navcard`; `.tgroup.round`; the detail island; desk cards padding 20; page heading. `chrome.js`: phone search bar / round menu, desk rows, `renderNav`. `app.js`: no zoom; panes from `P.paneTop`, desk panes with the content inset. `filter.js`: labelled results islands. `keyboard.js`: no middle strip. `overlay.js`: the bottom zone. `guides.js`: draws the guide's lines with their values and lines. `spacing-measure.js`, `.sh`, `spacing-report.py`: section 5.

## 5. Measurement

`spacing-measure.sh after` (30 views; `before` runs the same script on `site/_r4a/`). Full lists: `shots/guide/report-after.txt`, `report-before.txt`, raw `measure-*.jsonl`.

```
TOTAL checks 8106  off-guide 0  misaligned 0
UNIQUE off-guide 0  misaligned 0
guide rules checked and met: 273 checks from 67 lines (M:42 … M:266, G:121 … G:352, A:29-30, A:81, A:174)
values where the guide is silent, checked against the code: 56 checks from 32 named sources
round 4, same script: TOTAL checks 8167  off-guide 1120  misaligned 220 (unique 191 / 51)
```

The motion checks run on the held clock in `portrait-apps` (M:266) and `desk-apps` (G:327-336). What the script cannot see: colour contrast on a real panel, the phone's font hinting, touch feel.

## 6. Shots

`shots/guide/`: `before-<view>.png` (round 4, served from `site/_r4a/`), `after-<view>.png`, `pair-<view>.png` (before | after), `guides-<view>.png` (`?guides=1`). 2x headless Chromium on zao, clock held at 20.7 s. Views: portrait apps, processes, graphs, detail, confirm, filter, More, Tune, scrolled; landscape apps, keys, detail; desk apps, detail, processes, graphs, confirm, filter, More, Tune, scrolled, compact (760 × 700), narrow (420 × 700); narrow phone 324 × 900; tile and card; strip and tiny.
