# asama process manager: conformance to Denial's written design standard (round 3)

> Superseded in round 5 by `GUIDE.md`: Simon's rule is that the written guide wins, so every conflict in section 8 below is now resolved to the guide (GUIDE.md section 3 maps each one).

Scope: materials, geometry, scrolling, transitions, notices, motion. The direction, `plan(w, h)`'s structure, gestures, keys, Tune and Copy, and the live data stay as Simon approved them.
Read for this pass (all seven, in full, at `/tmp/denial-up/docs`, HEAD bff99b71): `GLASS_UI_DESIGN_SKILL.md` (G), `APPLICATION_MATERIALS.md` (A), `APPLICATION_THEMING.md` (T), `MOBILE_APP_MATERIALS.md` (M), `MOBILE_APP_INSETS.md` (I), `LIQUID_MOTION.md` (L), `PHONE_AND_MONITOR.md` (P). A rule is cited as letter and line, for example G:317.
Checked against the code, not only the documents: the Flutter SDK that implements the contract (`packages/denial_flutter_sdk/lib/src/widgets/application_material.dart`, `theme/application_material_policy.dart`, `theme/application_theme.dart`, `widgets/surface_geometry.dart`), denial-look (`/tmp/da/libraries/denial-look/src/lib.rs`, HEAD 364d2bf), Packages' `chrome.rs` and Settings' `settings.rs` wide layout.
Visual references: `assets/screenshots/glass-dashboard.png` (a copy made 1,800 px wide), `glass-launcher.png` and `desktop.png` were opened. They show the shell's glass in glass mode (the Dashboard panel with its cards, the launcher, the top bar's meters, an older blue Settings), not an app built to the contract. The contract says its approved screenshot is not a packaged asset (G:11-13). So there is no picture of the contract itself to compare with, and none of any surface with transparency off.
Shots: `shots/conform/pair-<name>.png` is before (round 2, served from `site/_before/`) beside after, 2x, clock held. `after-<name>.png` alone where there is no before.

## 1. Which document governs which shape

| Shape | Shell (P:3-7, P:13) | Governing document | Mock-up input |
|---|---|---|---|
| Phone portrait 405 × 896, landscape 896 × 405 | the phone's panel: mobile shell | M and I (A:3 sends phone apps there) | `shell: 'phone'` (status strip and gesture zone present) |
| Desk 1440 × 900 | a desk: desktop shell | G, with A as its SDK contract (M:8-9 sends desktop apps there) | `shell: 'desk'` (no insets, I:106-110) |

`plan()` takes the shell as an input (`o.shell`), like the pointer. It changes no structure threshold. It decides only: one top group or separate command groups, whether tabs give way to the field while typing, where readouts go, the footer, and the reveal gap.

## 2. What the contract does when transparency is off (Simon's setting)

Verified in the SDK code, `DenialMaterialPolicy.resolve` (`application_material_policy.dart:32`) and `DenialApplicationTheme.background` (`application_theme.dart:84`):

| Surface | Glass mode | Transparency off |
|---|---|---|
| Window backing | glass tint #000000 at window opacity, at least 3/255; Denial frosts the desktop behind it | opaque canvas #22211F (G:231, A:173-174) |
| Content sheet | opaque canvas | opaque canvas. Same colour as the window, so the sheet's edge cannot be seen |
| Cards | opaque raised #2C2B29 | the same |
| Navigation and command groups | black tint at app-panel opacity, blur of what is under them | opaque black #000000, no blur filter (the code skips it at opacity 1) |
| Menus, dialogs | opaque raised | the same |
| Floating edge and shadow | on navigation and command groups | the same: they do not depend on the mode (`application_material.dart:82-105`) |
| Reveal gap (36% of the height, 160 to 280 lp) | shows the desktop above the sheet | stays in the layout (`application_material.dart:276`) and shows plain canvas: an empty band above the content that scrolls away |

So with transparency off the contract's look is: canvas everywhere, raised cards, black floating groups for navigation and commands. The reveal gap has nothing to reveal. See row D6.

## 3. Desk (G and A)

| # | Rule | Doc:line | Before | Now | Shot |
|---|---|---|---|---|---|
| D1 | Commands float as small glass groups with the window showing between them. Search is one group; related actions share another. No attached full-width toolbar | G:89-98, G:109-112, G:135-137, A:19-21 | Not met: one black group across the whole width held tabs, field and More | Fixed: three groups (navigation, search, actions) | `pair-desk-apps.png` |
| D2 | The search field is unfilled inside its own group; the group is at most 320 lp; 24 lp to the actions | G:136, G:294-295 | Not met: a filled field inside the big group, 420 units wide | Fixed: unfilled, 320 lp (356 units), 24 lp gap. It stays in place while it is in use; the count and Clear are inside it | `pair-desk-filter.png` |
| D3 | Navigation and top groups stay fixed | G:323 | Not met while typing: the tabs gave way to the field (the phone's rule) | Fixed in `plan()`: on a desk the tabs stay while typing | `pair-desk-filter.png` |
| D4 | Glass belongs to navigation and commands. Readouts and tables stay opaque | G:130-133 | Met at 1440 × 900. Not met in a desk window 900 to 1099 units wide: CPU and Memory meters sat in the glass | Fixed: on a desk the meters are a card on the sheet (`P.metersCard`) | no shot at the three sizes |
| D5 | Selection in a material is a subtle fill, not a second surface | G:132-133, A:60-61 | Partly: a filled track inside the group | Fixed: the navigation group is the track; the marker's corner is nested from the group's | `pair-desk-apps.png` |
| D6 | The sheet starts 36% down the window (160 to 280 lp), less the command row, at least 56 lp. The whole sheet scrolls, is at least one viewport tall | G:290-291, G:317-321, A:27-40 | Not present | **Built, off by default** (`plan.js revealGap`, Tune "Desk: where the content sheet starts", `?reveal=contract`). Reason: section 2. Default is the sheet directly under the command row. This is a deviation; see conflict C1 | `after-desk-reveal-contract.png`, `after-desk-reveal-scrolled.png` |
| D7 | Content scrolls in a viewport under the command row; no fade, no mask | G:323-325, A:45-47, `application_material.dart:281-301` | Partly: content passed behind the groups (the phone's rule), so a row showed between the group and the sticky table header | Fixed: on a desk the viewport starts under the command row; the header sticks at its top edge | `pair-desk-scrolled.png` |
| D8 | Cards are opaque raised; only navigation and command groups float (edge and shadow) | G:121-128, `DenialMaterial` assert | Partly: every card had the floating shadow | Fixed: no shadow on cards on a desk. The side sheet, menus and dialogs keep one | `pair-desk-apps.png` (small) |
| D9 | Menus and dialogs are opaque raised, not glass | G:127, G:139-141, A:81, A:172 | Not met: black glass menus and Keys sheet | Fixed: raised | `pair-desk-more.png`, `pair-desk-sortmenu.png`, `pair-desk-keys.png` |
| D10 | Menus stay anchored to the control they come from | G:139 | Partly: F6 and F9 opened at the window's right edge | Fixed: F6 opens under the sorted column's header, F9 at the focused row | verified in the page: the menu's right edge is on the header's, 4 px under it |
| D11 | A tab change fades only the page's contents, out then in, 160 ms in total; no first-build fade; reduced motion: none; the latest tab wins; going back cancels; what leaves takes no input | G:327-336, A:53-59 | Not met: panes slid side by side (the phone's rule); islands rose in at launch | Fixed on a desk: 80 out, 80 in, contents only; no launch motion | verified in the page: at 40 ms the old contents are at 0.21 and take no input; at 100 ms the new are at 0.73 |
| D12 | Errors live at the bottom, with details and dismiss, and stay while content scrolls. No second floating notification | G:338-342, G:413-417 | Not met: every notice was a chip for 1.8 s | Fixed: a footer. An error stays until dismissed and has Details and its action | `pair-desk-notice-error.png`, `after-desk-closing-details.png` |
| D13 | The footer is opaque canvas across the whole width; at most half the body, then it scrolls | G:344-348, A:48-52 | Not present | Fixed (`plan.js footerMax`, `footerH` is an input) | `pair-desk-closing.png` |
| D14 | Work under way shows in the same indicator: a line that keeps moving, real status, elapsed time, no made-up percentage. A failure replaces it and stays | G:408-417, G:432-439 | Not met: only the row said `Closing…` | Fixed: `Closing Telegram… 3 s` with a moving line; after 5 s `Telegram is not closing. It did not answer Close.` with Force close | `pair-desk-closing.png` |
| D15 | Empty state: icon, short title, explanation, one next action; copy centred, at most 360 lp | G:358-362 | Not met: left aligned, no action | Fixed: centred, 360 lp; the empty filter has `Clear the filter`. `No apps are open` has no true action to offer, so it has none | `pair-desk-noapps.png`, `pair-desk-filter-empty.png` |
| D16 | Group related actions on one glass surface, with a short separator; no glass panel per button | G:135-137 | Not met on Processes: `Tree` and the count were chips on the canvas | Fixed: Tree is a toggle in the actions group beside More; the count is in the footer line of the table | `pair-desk-processes.png` |
| D17 | Neutral black glass; warm charcoal only for content; palette values | G:198-211, A:138-141 | Met | Unchanged | |
| D18 | Keep the user's accent, font and appearance | G:213 | Met (#D0BCFF, dark, DejaVu Sans on asama) | Unchanged | |
| D19 | Focus traversal, tooltips, selected semantics, keyboard access, Ctrl+F | G:364-366 | Met | Unchanged. Icon buttons in the groups are 44 units | |
| D20 | Do not fake the desktop: no wallpaper, no gradient to show blur | G:105-107 | Met | Unchanged. The mock-up draws no backdrop | |

## 4. Phone (M and I)

| # | Rule | Doc:line | Before | Now | Shot |
|---|---|---|---|---|---|
| M1 | Scrolling top: the list's own top group leaves with the content, one to one, and comes back as soon as it scrolls back. It stays while the search is in use | M:209-213, denial-look `mobile::ScrollAway` | Not met: the group was fixed | Fixed (`chrome.js followScroll`). A table's header then sticks at the top | `pair-portrait-scrolled.png`, `pair-portrait-scrolled-back.png`, `pair-landscape-scrolled.png` |
| M2 | The tab bar stays put while the keyboard is up, under its glass. Nothing hides or moves out of the keys' way | M:121, M:135-138 | Not met: `plan()` hid the bar while typing | Fixed in `plan()`: the bar stays | `pair-portrait-filter.png` (the bar shows faintly through the stand-in keys) |
| M3 | Between tabs the screens slide and the tab bar's accent pill slides along, 300 ms, decelerate | M:266 | Partly: the panes slid, the pill jumped | Fixed | verified in the page: pill at 136 of 47 → 197 after 60 ms |
| M4 | Glass groups stay in place and fade their contents | M:255-256, Packages `top_group` | Not met: contents changed at once | Fixed: out 100 ms, in 140 ms from 140 ms (`motion::GROUP_*`) | verified in the page |
| M5 | A chip is one line of about 24 characters; chip text is 12 in the foreground colour; a short notice is a chip for 1.8 s | M:34-35, M:99, M:194-195 | Not met: 39 to 52 characters (`Not closed. The password was not accepted.`), 13 text | Fixed: each long notice has a short form for the chip (`Password not accepted`, `Still stopping`, `tailscaled started again`); 12 text. The reason stays where text is read: the row's second line, the sheet's facts | `pair-portrait-notice-error.png` |
| M6 | Every tappable control takes 48 | M:94 | Not met: table headers 28, segments 36, the sheet's process rows 40, text actions 41, inline Force close 36 | Fixed: hit areas of 48; the drawn sizes stay. The sheet's process rows are 48 high | `pair-portrait-detail.png` |
| M7 | Back: the keyboard goes first and the field lets go of the focus; the next Back ends the field and clears it. `back` and `escape` are one action | M:148-163 | Partly: one Back did both; only Escape was bound | Fixed: two steps when text was typed; `BrowserBack` and `GoBack` run the same action | verified in the page |
| M8 | An empty state is one island with one action | M:199-203 | Partly: no action | Fixed for the empty filter (`Clear the filter`). Not in the short band over landscape keys: no room, and the field's Clear is above it | `pair-portrait-filter-empty.png` |
| M9 | Islands in a run of three or more drop the shadow | M:56-57 | Not met in the strip (up to five cells) | Fixed | `after-strip.png` |
| M10 | Four materials; controls in an island get the foreground at 0.08; a label of one island goes inside it; errors in chips are error text with an icon; destructive fill only on a confirm | M:24-37, M:58-66 | Met (round 2) | Unchanged | |
| M11 | Top group at the status strip plus the gutter, 56 high; content from the group's upper edge, under the bars and the gesture zone; only the gutter clips it; never faded | M:119-120, M:237-249 | Met (round 2) | Unchanged | |
| M12 | Tab bar: anchored, full width, opaque raised in an opaque window, edge on top only, gesture zone inside it, accent pill | M:121, M:204-208 | Met | Unchanged | |
| M13 | Confirmation: an island above the gesture zone, the rest dimmed, Cancel plain, action in the destructive fill; no centred modal | M:196-198 | Met | Unchanged | `pair-portrait-confirm.png` |
| M14 | Long-press: lift to 1.03, dim to 28%, action group under the row | M:185-189, M:265 | Met | Unchanged | |
| M15 | Results for a top field list downward from it, best match first; the top group stays while typing | M:141-144 | Met | Unchanged | |
| M16 | No controls in the gesture zone; side edges are the shell's Back, no edge rails | M:124-125 | Met (24 dead zone) | Unchanged | |
| M17 | Launch: islands rise 18 and fade in, 120 + 45 per item, 380; reduced motion ends at once | M:261, M:271-272 | Met | Unchanged | |
| I1 | The shell reserves the status strip above the app and paints it with the buffer's pixel at (5, 5): keep that pixel on the backing | I:3-8, I:139, M:118 | Met | Unchanged; the scrolled-away group is clipped at the same line | |
| I2 | With the keyboard up the bottom inset is the keyboard's height alone | I:91-93 | Met | Unchanged | |
| I3 | A window on a desk gets zero insets | I:106-110 | Met | Now also the test for `shell: 'desk'` | |

## 5. Liquid motion (L; Simon has `liquidAnimations` on)

| # | Rule | Doc:line | Before | Now |
|---|---|---|---|---|
| L1 | Values are liquid: a fill pours from the old value to the new on the level spring (k 300, ζ 0.8) | L:17-19, L:68 | Partly: critically damped SETTLE spring | Fixed on the phone: the row fill pours on the level spring. Desk keeps SETTLE |
| L2 | Springs, never durations, for what holds a value | L:10-12 | Not met: the segment marker snapped | Fixed: the marker slides on SNAPPY (Settings' `segmented` does the same) |
| L3 | The finger is direct; past an end the body stretches like rubber, one haptic pulse, springs back | L:24-29, L:79 | Partly: 1:1, hard stop at rest, a row that only reveals followed the finger all the way | Fixed: past either end the row stretches by 28 × (1 − 1 / (1 + p / 60)); `navigator.vibrate(8)` once. Verified: reveal at 149, finger at 300 → row at 169 |
| L4 | Reduced motion and the Liquid animations switch settle every spring at once | L:47-50 | Reduced motion: met. No switch | Fixed: Tune "Liquid animations" (default on); off: fills settle at once, ends are plain stops |
| L5 | The surface lags and rings (slosh) | L:17-19, L:69 | Not present | **Held back**: about 20 fills change every second; ringing edges on all of them is noise. BRIEF §7 held back rolling numbers for the same reason |
| L6 | No opacity layers: text over a fill is painted twice | L:32-34 | Not met: the fill is the accent at 0.20 | **Kept**: the 0.20 tint and Tune's `fillAlpha` are the approved direction. A real build can paint it as a solid mixed colour with the same look |
| L7 | Bead birth and death, tug on each step, widen under the finger | L:13-16, L:20-23, L:30-31 | Not present | Not applicable: these are for a control that appears and holds a value (the volume HUD). This app has none |

## 6. Phone and monitor (P)

| # | Rule | Doc:line | Status |
|---|---|---|---|
| P1 | A window follows the policy of the screen it is on | P:13 | Now an input: `shell`. The same window can change shell while it runs (P:22-24); state survives because it is not in the layout |
| P2 | The on-screen keyboard shows only on the phone; a field on a desk never opens it | P:31-32 | Fixed: the stand-in keyboard needs `shell: 'phone'` (before: any touch pointer) |
| P3 | Status bar, Back gesture and rotation stay with the phone | P:46-47 | Met: a desk window has no status strip and no gesture zone |
| P4 | On the phone a minimized window pauses; on a desk it keeps drawing | P:13-15 | Met: `Paused in background` is said only of apps whose window is on the phone |

## 7. Application theming (T)

Not applicable. The document is about one adapter that writes Kitty's `background_opacity` from the window glass opacity (T:8-12). It gives no rule for a Denial app.

## 8. Conflicts, and what I followed

| # | The conflict | Sources | Followed | Why |
|---|---|---|---|---|
| C1 | Reveal gap. The contract and its code keep a 160 to 280 lp gap above the sheet in every mode. With transparency off it reveals nothing. Denial's own current Settings on a desk (GPUI, `settings.rs:2118 wide_layout`) has no gap at all | G:290, `application_material.dart:276` vs `settings.rs` | **No gap by default; the contract's gap is one Tune switch away** | The gap's stated job is to reveal the desktop (G:91). In an opaque window it costs eight table rows at 1440 × 900 (243 units) and gives nothing. Cost of my choice: the default is not the literal contract. Simon should judge both shots |
| C2 | Which program is the reference for a desk app. The contract describes the Flutter frame (Plugins, the old Settings). CHANGELOG, Unreleased: "The Flutter Settings application is gone"; Settings is now GPUI and "drawn to Denial's mobile materials" on the desktop too. No program in either clone uses `DenialApplicationFrame` (verified by grep) | G:36-45 vs CHANGELOG:77-84, `/tmp/da/apps/settings/README.md` | The contract for composition and materials (task instruction: it is the authority for desktop apps); denial-look for sizes | The contract's composition can be built with denial-look's pieces. Cost: the desk shape now differs from how Settings looks today (no separate groups, no footer there) |
| C3 | Corner geometry. Contract: nested radius = max(4, container − inset) from the window radius (14 in the SDK: 28 × 0.5), so groups 6 and cards 4. CHANGELOG and M: two roundness settings; "inside their windows, apps round their islands, groups and controls with the interface roundness", on the desktop too. denial-look: window 10, interface 24, islands and groups 18, controls 12 | G:240-277, A:112-134 vs CHANGELOG:85-93, M:83-86, `lib.rs:395-409, 567` | denial-look: 18 / 12 / nested | Newer, says "desktop" in words, and is what Simon's two settings (0.5, 1.2) mean. The contract's principle (a child's corner comes from its container and the real inset) is kept through `nested_radius`. New nested corners in this pass are derived the same way (navigation marker 11 = nested(18, 7)) |
| C4 | Gutter. Both documents say 8 (and M names `INSET` as its source). `INSET` is 6 | G:288-289, M:82 vs `lib.rs:376` | 6 | BRIEF's earlier choice; the code is what draws on the phone. The document's number is stale |
| C5 | Minimum radius. Documents 4, code 3 | G:246, M:85 vs `lib.rs:384` | 3 | As C4 |
| C6 | Floating shadow and edge. Documents: blur 24, y 6, edge 0.75. Code: blur 17, y 4, edge 0.5 | G:181-188, M:91-92 vs `lib.rs:137-139` | Code | As C4. Backdrop blur 40 (M:93) vs 28 (`lib.rs:147`) is the same kind; it does not show with transparency off |
| C7 | Status strip and gesture zone. Documents: 48 and 52 lp (I: 48 and 24 for a self-managed surface). Code: 34 and 37, divided by the app zoom | M:118, M:124, I:106 vs `lib.rs:271-274` | Code | The documents count the shell's pixels, the code the app's own (apps are drawn larger). Not measured on asama; see Open 2 |
| C8 | Reveal gap in a compact window: 32 in one document, 24 in the other and in the code | G:306-307 vs A:46-47, `application_material.dart:271` | Neither (no compact frame built) | Flagged only |
| C9 | Tab change on a wide window. Contract: fade 80 + 80. Settings' wide layout: fade out 160, then islands rise in 240. Phone: slide 300 | G:327-330 vs `settings.rs` / Settings README, M:266 | Desk: the contract's 80 + 80. Phone: slide | The contract is the desk authority; both desk sources agree on "contents only, no slide" |
| C10 | First build. Contract: no initial fade. denial-look Settings: islands rise at launch on a desk too | G:329-330 vs `settings.rs` ("Only launch moves the list's islands") | Desk: no launch motion. Phone: launch as M:261 | As C9 |
| C11 | Section label. M: inside its island, accent, uppercase, 12. Packages `group_label`: 15 bold, sentence case. Simon: no all-caps | M:170-171 vs `parts.rs:129`, CONTEXT.md | Packages' label (round 2) | Simon's rule and the code agree |
| C12 | Row tile. M: avatar 46 in rows. Packages: `ROW_TILE` 40 | M:98 vs `parts.rs:19` | 40 | Rows here are Packages' rows |
| C13 | Phone search field. M: the field takes the group's place. Packages: a control-filled field inside the glass group. Contract (desk): unfilled in its own group | M:119 vs `chrome.rs:108-123` vs G:136 | Phone: Packages' filled field in the group. Desk: unfilled group | Each shell follows its own source |
| C14 | Menus. M: action menus are glass groups. Contract: menus are opaque raised | M:31-33 vs G:127, G:139-141 | Phone: glass. Desk: raised | Each shell follows its own document |
| C15 | Content width. Contract: centred, 920 lp. Settings: centred, 960. Mock-up: 960 units, not centred | G:298 vs `settings.rs:87` | **Kept left aligned** | The space at the right is where the side sheet opens. Centred rows would move 127 units each time the sheet opens. Cost: differs from both sources when no sheet is open |
| C16 | Accent. Contract: "Reserve accent color for actions, selection and status". The approved hero is the accent row fill, a data mark | G:142 vs BRIEF §0 | **Kept** | Approved direction. The shell's own top bar draws its meters in the accent |
| C17 | Keyboard. M and I: the app gets the keyboard's height once (`inset(height, duration)`); nothing moves out of the keys' way. The approved landscape filter reads the split keyboard's rectangles, puts the measure in the middle strip and flows results into columns | M:135-138, I:70-78 vs BRIEF §3 | **Kept** | Approved behaviour, for Simon's split keyboard. Cost: `denial_keyboard_inset_v1` carries a height only, so a real app cannot know the middle strip today. See Open 3 |
| C18 | Sidebar. Contract: navigation is a 216 lp card at the left on a desktop; horizontal navigation below 800 and for Welcome | G:287, G:304-308, G:66 | Horizontal navigation group at 1440 × 900 | Two destinations. A sidebar would be a fourth column beside the graphs (340), the table (960) and the side sheet (400): 1,916 of 1,600 units. `plan()` is kept |

## 9. Rules that did not apply

| Rule | Doc:line | Why |
|---|---|---|
| Window backing at least 3/255; native client keeps alpha; no second whole-window blur | G:152-172, A:89-103 | Transparency off: the window is opaque canvas. A real build must still not claim an opaque region (M:72) |
| Three independent opacity settings | G:220-226, A:154-163 | The app reads them through the look; none is shown here |
| Wallpaper page, Welcome wizard, donation content, plugin compatibility and Apply | G:52-86, G:419-429 | Other apps' content |
| Page heading on the sheet, semibold | G:352-356 | The desk shape has no page title: the navigation marks the page (as Settings' wide layout) |
| Search moves under the actions below 440 lp | G:310-313 | `plan()` has its own rule there: the field becomes an icon and takes the navigation's place while in use |
| Messages, Calls, Contacts, Dialer, In call screens; composer; call bar | M:169-230 | No such screens |
| Chips for day, time, count on the frost | M:34-35 | The phone keeps the count and action chips on Processes; a desk has none |
| System insets for a self-managed surface (48 top, 24 bottom) | I:95-116 | The app does not declare `set_self_managed`; Denial keeps the strip |
| Scene geometry, strip sampling, build notes | I:118-232 | Compositor internals |
| Power, lock, wallpaper and Monitor settings, the wire request | P:38-81 | Shell behaviour |

## 10. Open

1. **Reveal gap default (C1).** One decision for Simon: desk content starts (a) under the commands, as now, or (b) 36% down, as the contract's frame does in every mode. Shots: `pair-desk-apps.png` and `after-desk-reveal-contract.png`.
2. **Does a denial-look app on asama draw opaque at all, and at what size? Not verified; it matters for every screen.** Read on asama today (read-only): `/etc/denial/outputs.conf` has `scale=DSI-1,2` for the 1216 × 2688 panel; `/etc/xdg/denial/settings.json` has `apps.scale 1.25` and `transparencyMode off`; `~/.config/denial/settings.json` is 326 bytes and has no `appearance` section. Upstream denial-look reads only `~/.config/denial/settings.json` (`lib.rs settings_path`) and takes glass when `transparencyMode` is missing (`lib.rs:528`). Inferred: unless asama's Denial build gives the `/etc/xdg` defaults to denial-look, a denial-look app there draws glass, not opaque black. Inferred: the app's own width is 608 ÷ 1.25 = 486 lp (540 app units), not 405 lp. Check on the phone: is Settings' top group solid black, and how wide is a row.
3. **Split keyboard (C17).** The middle strip needs the keyboard's rectangles. The inset protocol gives a height. A protocol or shell change is needed, or the measure stays in the top group.
4. **A narrow window on a desk** (for example tiled, 400 × 800) still uses the phone's anchored tab bar and chips on Processes (`after-desk-window-400x800.png`). The contract's compact form is horizontal glass navigation at the top. Not changed: it is outside the three shapes and it changes `plan()`'s structure.
5. **Keyboard motion.** A client should move its layout over the shell's `duration`, decelerating (I:88-89). The stand-in keyboard and the layout still change at once.
6. **Footer details** are invented text, marked "(Mock-up detail.)". The real text comes from the kill and Polkit results.
7. **Not judged on the phone.** Everything here is headless Chromium on zao at 2x with the phone's font files.
