# asama process manager — motion spec and tokens (PROTOTYPE)

## Motion

All rows run on one clock (`site/motion.js`); `window.seek(ms)` holds a frame, `window.play()` resumes, `?seek=ms` loads held. Reduced motion (`prefers-reduced-motion` or `?motion=0`): every tween and spring ends on its first frame; the Closing pulse holds at full size.

| Element | Kind | Trigger | Property | From → to | Start | Duration | Easing |
|---|---|---|---|---|---|---|---|
| Islands | structural | launch, phone only (a desk has no first-build fade) | y, opacity | +18, 0 → 0, 1 | 120 + 45·i (i ≤ 8) | 380 ms | ease-out cubic |
| Top group | structural | launch, phone only | opacity | 0 → 1 | 0 | 160 ms | ease-out cubic |
| Top group contents | structural | phone: the group changes what it holds (title, field, another tab's title) | opacity | 1 → 0, then 0 → 1; the group stays | 0 / 140 ms | 100 ms out, 140 ms in | ease-out cubic |
| Top group | focus travel | phone: the list scrolls | y, clip | leaves with the content 1:1, up to its height + 24; comes back 1:1 on any scroll back | 0 | – | – (`mobile::ScrollAway`) |
| Row fill width | data | tick (1 s) | width | old share → new | 0 | phone: LIQUID_MOTION level spring (k 300, ζ 0.8), or at once with Liquid animations off. Desk: spring SETTLE (380, 39) | spring |
| Segment marker | focus travel | another option picked | x | old option → new | 0 | spring SNAPPY (520, 44) | spring |
| Rows | structural | re-sort (3 s), measure change | y | old slot → new slot | 0 | 300 ms | decelerate cubic-bezier(.2,.8,.2,1) |
| Swipe | focus travel | finger | x | follows 1:1. Past an end (right of rest; past the reveal on a row that only reveals) it stretches: 28 × (1 − 1 / (1 + p / 60)), one haptic pulse | 0 | – | – (LIQUID_MOTION, principle 5) |
| Swipe return / reveal | focus travel | release under 70%, or a reveal-only row | x | → 0, or → reveal | 0 | spring BOUNCY (460, 34), release velocity | spring |
| Row closing | structural | last pid exited | opacity; height | 1 → 0; row → 0 | 0 | 150 ms; 240 ms | ease_in; decelerate |
| Long-press lift | focus travel | 400 ms hold | scale, shadow | 1 → 1.03, floating → lift | 0 | 120 ms | ease-out cubic |
| Dim | structural | long-press, bottom sheet, confirm | black alpha | 0 → 0.28 | 0 | 160 ms | ease-out cubic |
| Action group | structural | long-press | opacity | 0 → 1 | 140 ms | 140 ms | ease-out cubic |
| Bottom sheet | structural | tap row | y | off-screen → rest | 0 | 300 ms | decelerate |
| Sheet out | structural | Back, ✕, swipe down | y | rest → off | 0 | 160 ms | ease_in cubic-bezier(.42,0,1,1) |
| Sheet drag back | focus travel | release under 25% and slow | y | finger → rest | 0 | spring SNAPPY (520, 44) | spring |
| Side sheet | structural | Enter / tap (w ≥ 880) | x, opacity | +32, 0 → 0, 1 | 0 | 240 ms | decelerate |
| Side sheet out | structural | Escape / ✕ | x, opacity | 0, 1 → +32, 0 | 0 | 160 ms | ease_in |
| Confirm island | structural | Force close | y, opacity | +17, 0 → 0, 1 | 0 | 240 ms | decelerate |
| Refusal | focus travel | Polkit cancelled or wrong | x | ±10, 3 swings, dying | 0 | 480 ms | motion::shake |
| Tabs, phone | structural | tab change | x | side by side, one pane width; the tab bar's pill slides along | 0 | 300 ms | decelerate |
| Tabs, desk | structural | tab change | opacity of the page's contents only | 1 → 0, then 0 → 1; the sheet and the groups stay. The latest tab wins; going back cancels | 0 / 80 ms | 80 ms out, 80 ms in | ease-out cubic |
| Footer line, desk | idle | a close is under way | x | a 30% bar crosses the line | 0 | loop 1.4 s | linear; it holds still with reduced motion |
| Filter results | structural | each typed key | opacity | 1 → 0 (100), hold, 0 → 1 (140) | 0 / 140 ms | 280 ms total | ease-out cubic |
| Closing wait | idle | Closing… state | dot scale | pulse 0.62 ↔ 1 | 0 | loop 1.18 s | motion::pulse (cos) |
| Notice chip | structural | `Hades closed` etc. | opacity | 0 → 1 → 0 | 0 | 160 in, 1800 hold, 160 out | ease-out cubic |
| Menu | focus travel | More, Sort, F6, F9 | opacity | 0 → 1 | 0 | 160 ms | ease-out cubic |
| Sparkline | data | tick | path | one sample left | 0 | 0 | none (as the top bar) |

## Tokens (round 6: resolved, not copied)

Round 6 follows Simon's Denial design skill: where docs and code differ, what upstream's apps do. `SKILL-ALIGN.md` has every value with its source.

- Theme: `site/look.js` resolves Simon's settings (`theme-settings.js`, generated from `data/settings-defaults.json`) by denial-look's `Look::from_settings`: palette DARK (canvas #22211F, raised #2C2B29, foreground #F2F1EF, secondary #BBB9B5, separator #B5B2AB at 0.141, error #FF8A80); accent = the custom accent (#D0BCFF for his theme); `on_accent = on(accent)` (#292825); `accent_text = readable_toward(accent, foreground, canvas)` (the accent itself: 9.4:1 on canvas); transparency off, so the backing is canvas, islands raised, glass and chips opaque black; DESTRUCTIVE #D2453B; fills 0.08 / 0.16 / 0.05, panel 0.05. No stylesheet holds a theme colour.
- Units: one app unit = APP_ZOOM 0.9 × apps scale 1.25 = 1.125 lp. On the phone lp = CSS px × devicePixelRatio ÷ 2 (asama's output scale).
- Radii (interface roundness 1.2 → I 24): `group_radius` 18, `control_radius` 12, Settings panel 10, segment marker 9, `MIN_RADIUS` 3, tile 0.24 × side, pills round.
- Space: INSET 6, CONTENT_EDGE 12, ISLAND_GAP 10, TOUCH 48, GROUP_HEIGHT 56, TAB_BAR 52, GESTURE_INSET 41.1, status strip 34 lp at the client scale; Packages rows: tile 40, pad 12, gap 12, row 60; Sensors PAD 16, COLUMN 560; Settings wide: list 320, page ≤ 960 centred, INSET padding; Calls menus p 4.
- Floating: edge 0.5 at foreground 0.12; shadow y 4 blur 17 at 0.18; lift y 7 blur 21 at 0.35; backdrop blur 28 (skipped: opaque).
- Type: DejaVu Sans Book and Bold (asama's only family). Section label 15 bold (Packages), sentence case; row name 16 bold; second line 13; chip 12; graph reading 26 (Sensors).
- Shell surfaces (quick tile, dashboard card): `ShellColorScheme.dark` and `ShellAccentPalette` (primary = the accent, onPrimary black on it); tile radius scaledRadius(20) = 24; DashboardCard surfaceContainerLow at card opacity 0.44, hairlineSoft border, radius 24, padding 16.

Desk motion in round 6 (Settings arrival): a tab change fades the page out over OUT 160, then its islands rise in (IN 240, rise 17, 18 apart, decelerate); launch rises the islands as on the phone. The table above keeps round 5's desk rows for the record.

## Tokens (round 4, superseded)


- Palette `palette::DARK` (denial-look `lib.rs`): canvas #22211F, raised #2C2B29, foreground #F2F1EF, secondary #BBB9B5, separator #B5B2AB at 0.141, error #FF8A80, accent #D0BCFF (Simon's `customAccentColor`), on-accent #292825, DESTRUCTIVE #D2453B, glass #000 (opaque with transparency off), edge foreground at 0.12, shadow y 4 blur 17 alpha 0.18, lift y 7 blur 21 alpha 0.35, CONTROL / PRESSED / HOVER fill 0.08 / 0.16 / 0.05.
- Radii (interface scale 1.2): island and group 18, control 12, segment marker 9, panel inside a sheet 10 (Settings `panel`: nested(18, CARD_INSET 8)), app tile 0.24 × side (Packages `tile`), chip round.
- Space: INSET 6, CARD_INSET 8, CONTENT_EDGE 12, ISLAND_GAP 10, PAD 16, TOUCH 48, GROUP_HEIGHT 56, TAB_BAR 52, status 34/0.9, gesture 37/0.9; rows: tile 40, pad 12, gap 12, text at 64; icon 22. Layout gaps use 2 4 6 8 10 12 16 only. A hairline between rows starts at the text and runs to the island's edge (`island_list`).
- Type: DejaVu Sans, Book and Bold only (asama has no other family, so denial-look's fallback list ends there; SEMIBOLD draws as Bold). Top-group title 20 bold, island label 15 bold, row name 16 bold (14 regular at pointer density), second line 13, chip and column header 12, reading 26 bold (Sensors), meter value 15 to 17 bold; tabular numbers on the whole app; monospace (DejaVu Sans Mono) only for command lines.
- Fills: control 0.08, pressed 0.16, hover 0.05, panel 0.05 (Settings `PANEL_FILL`). Row fill: accent at 0.20 (the highest alpha that keeps a 13 secondary line over it at 4.5:1). Segment marker: foreground at 0.16, not the accent. Small-meter caption: #C2BACF (the top bar's `captionColor`, secondary 35% toward the accent).
- Sparklines: small meters as the top bar (line 1.5, accent 0.35 → 0); graphs as Sensors (line 2, accent 0.32 → 0).
- App tile colours: `palette::AVATARS` by Packages' hash of the package name; initials in the light foreground.
- APP_ZOOM 0.9: the app is laid out in app units (lp ÷ 0.9) and zoomed 0.9.
- Quick tile (shade): 340 × 62, radius 24, icon box 38, title 18 bold, subtitle 14 (`quick_settings_tiles.dart`, ShellColorScheme dark).
