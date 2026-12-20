# Tasks: motion

Every move answers an input or shows a change. Every timing, curve and
spring is denial-look's (`libraries/denial-look/src/lib.rs`, `motion::*`,
and `spring.rs`), read the way upstream's apps read them. Where the approved
mock-up (`DIRECTION.md`, its motion table) and upstream's apps differ, the
app does what upstream's apps do; the last column says which.

Sources are denialwm/denial-apps at `364d2bf` and denialwm/denial at
`bff99b71`. `L:` is `libraries/denial-look/src/lib.rs`, `M:` is denial's
`docs/MOBILE_APP_MATERIALS.md`, `Q:` is denial's `docs/LIQUID_MOTION.md`.

## How it runs

- **One clock per move.** A move is a `denial_look::Tween` or
  `denial_look::Spring` kept in the view (`src/app/moves.rs`, `live.rs`,
  `layers.rs`) and read with the frame's `Instant`. No move is a timer.
- **Reduced motion.** `Look::tween` and `Look::spring` take Denial's
  `animations.durationScale` (`L:560`); at 0 every tween is finished when it
  is made and every spring settles at once (`L:664`, `spring.rs:156`), so the
  app shows end states only. The scale also stretches every duration below.
  The two loops (the "Closing…" dot) never start (`motion.rs:132`).
- **Liquid animations.** `appearance.liquidAnimations` (on until set off)
  decides the two liquid behaviours, as the shell's `liquidMotionReducedOf`
  does: the pour of a fill on a phone, and the rubber end of a swipe. Off,
  a fill steps and a swipe stops at its end. denial-look does not read the
  setting; Tasks reads it when the settings file changes, never in a frame.
- **Who draws a frame** (denial-apps AGENTS.md, rules 3 and 4). The page,
  the detail sheet and the layer over the page are three views. Each asks
  for frames only while something of its own moves
  (`denial_look_gpui::motion::drive`):
  - a move of the page (launch, tabs, a new order, a swipe's spring, a row
    that goes) draws the page;
  - the sheet coming, going or dragged draws the sheet, and the page under
    it keeps its last frame;
  - a menu, a confirmation and a notice draw on frames of the small layer
    over the page (`Live`), and the page keeps its last frame;
  - **a sample draws the page once.** A fill that pours after it is left
    out of the page and painted by `Live` at the place the page recorded,
    so the list is not laid out again for the pour. Measured on aka
    (release build, 608 × 1344 lp, 11 samples): 1 page frame per sample;
    9 more for the one new order among them.
  - The one move that keeps the page drawing is the "Closing…" dot: every
    frame while a close is under way, which ends when the app has gone or,
    after the 5 s of grace, when the row says "Not closing".

## The table

Kind is the motion-mockup skill's: focus travel answers an input, under
250 ms; structural changes what is on screen, 250 to 500 ms, one move at a
time; idle runs unasked, loops, and stops with reduced motion; data shows a
reading that changed.

| Element | Kind | Trigger | Property | From → to | Duration / spring | Easing | Source |
|---|---|---|---|---|---|---|---|
| Islands | structural | launch: the first frame the screen shows | top, opacity | +18, 0 → 0, 1 | 380 ms each, from 120 ms + 45 ms per island (the first 12) | ease-out cubic | `LAUNCH_*` `L:156`; Settings `Arrival::item` `settings.rs:267`; `M:261` |
| Top group | structural | launch | opacity | 0 → 1 | 160 ms (`GROUP_FADE`) | linear | Settings `Arrival::group` `settings.rs:287` |
| Row fills | data | launch | width | 0 → share | as "Row fill" below | spring | `Q:` principle 3 |
| Screens, phone | structural | tab change | left | side by side, one pane width, in tab order; nothing fades | 300 ms (`SLIDE`) | decelerate | Packages `Move::places` `packages.rs:129`; `M:266` |
| Tab bar pill | structural | tab change | left; glyph ink | old tab → new; secondary ↔ on-accent as the pill comes over | 300 ms (`SLIDE`) | decelerate | Packages `tab_bar` `chrome.rs:175` |
| Top group contents | structural | tab change to or from Graphs (the field is not there) | opacity | 1 → 0; 0 → 1. The field stays between Apps and Processes; the menu button always stays | 100 ms out (`GROUP_OUT`); 140 ms in from 140 ms (`GROUP_IN`) | linear | Packages `top_group` `chrome.rs:43`; `M:266` |
| Page, desk | structural | tab change beside the list | opacity, then top and opacity per island | 1 → 0; then +17, 0 → 0, 1 | 160 ms out (`OUT`); 240 ms in (`IN`), 18 ms apart (`IN_STEP`), from 160 ms | linear; decelerate | Settings `Arrival::fading`, `rising` `settings.rs:317-335` |
| Measure marker | focus travel | another measure picked | left | old option → new | spring 900, 60 (about 200 ms, no overshoot) | spring | Settings `segmented`, `sprung` `page.rs:518`, `parts.rs:120-157`. The mock-up's SNAPPY is not what Settings uses |
| Rows | structural | a new order of the same rows: the measure, the 3 s re-sort, the tree's switch | top | old place → new place; the island stays | 300 ms (`SLIDE`) | decelerate | mock-up "Rows"; `SLIDE` `L:174` |
| Row fill | data | a share changed: a sample, a measure | width | old share → new | phone: spring k 300, ζ 0.8 (level). Desk: SETTLE (380, 39). A new value bends the pour, with its speed | spring | `Q:68` level; `springs::SETTLE` `spring.rs:45`; mock-up "Row fill width" |
| Row | focus travel | finger or pointer down | fill | none → 0.16 (`PRESSED_FILL`) | 0 ms | – | Packages `pressable` `parts.rs` (GPUI's `.active`) |
| Row lift | focus travel | long press, 400 ms | shadow | none → lift shadow (y 7, blur 21, 0.35) | 120 ms (`LIFT`) | ease-out cubic | Messages `lift`, `lifted` `parts.rs:189`, `list.rs:234`; `M:265`. No scale: GPUI scales no element (`motion.rs:10`) |
| Dim | structural | long press | black alpha | 0 → 0.28 (`DIM_ALPHA`) | 160 ms (`DIM`) | ease-out cubic | `L:187`; Messages `dim` |
| Action group | structural | long press | opacity | 0 → 1 | 140 ms from 140 ms (`GROUP_IN`, `GROUP_IN_DELAY`) | ease-out cubic | mock-up "Action group"; Messages `action_group` |
| Swipe | focus travel | finger | left | follows 1:1, no spring. Past the reveal of a row that only reveals: 28 × (1 − 1 / (1 + p / 60)) | – | – | `Q:24` principle 5, `Q:79` rubber band |
| Swipe action | focus travel | finger | opacity | 0 → 1 between 60% and 100% of the reveal | – | linear in the distance | mock-up `gestures.js` `setX` |
| Swipe let go | focus travel | release | left | → rest, or → the reveal; a close sends the row back too | spring BOUNCY (460, 34), with the finger's speed (0.6 old + 0.4 new) | spring | `spring.rs:47`; `Q:80` |
| Closing… dot | idle | a close is under way | size | 0.62 ↔ 1 (`PULSE_FLOOR`) | loop 1.18 s (`PULSE_RATE` 1.7 half-turns a second); holds at 1 with reduced motion | sine | `motion::pulse` `L:227`; `Pulse` `motion.rs:124` |
| Row going | structural | its app is gone from a sample | opacity; then height | 1 → 0; row → 0, the rows under it come up with it | 150 ms (`VANISH`); then 240 ms (`IN`) | ease-in; decelerate | `VANISH` `L:202`; Markup `ops.rs:132`; mock-up "Row closing" |
| Detail sheet in | structural | tap a row | top; dim | under the edge → its place; 0 → 0.28 | 300 ms (`SLIDE`); dim 160 ms (`DIM`) | decelerate; ease-out cubic | Packages `Sheet::travel` `sheet.rs:327` |
| Detail sheet out | structural | Back, ✕, a tap beside it, a pull down | top; dim | where it is → under the edge; → 0 | 160 ms (`OUT`) | ease-in | mock-up "Sheet out"; Markup `sheets.rs:93` |
| Detail sheet drag | focus travel | finger on its head | top | follows 1:1 | – | – | `Q:24` |
| Detail sheet let go | focus travel | release short of a quarter of it, slower than 600 lp/s | top | → its place | spring SNAPPY (520, 44), with the finger's speed | spring | `spring.rs:43`; mock-up `sheetRelease` |
| Side sheet in | structural | Enter, double click (a wide list) | right, opacity | +32, 0 → 0, 1 | 240 ms (`IN`) | decelerate | mock-up "Side sheet"; 32 is Denial's `animations.panelTravel` |
| Side sheet out | structural | Escape, ✕ | right, opacity | → +32, 0 | 160 ms (`OUT`) | ease-in | mock-up "Side sheet out" |
| Confirm sheet | structural | Close, Force close, End session, a signal | top, opacity; dim | +28 (`BOTTOM_TRAVEL`), 0 → 0, 1; 0 → 0.28 | 160 ms (`DIM`) | decelerate | Messages `confirm_sheet` `messages.rs:1984`; Settings `dialog_sheet` `dialogs.rs:51`. The mock-up's 240 ms and +17 are not what they use |
| Filter results | structural | a key changed what is found (also the first key, and Clear) | opacity | 0 → 1 | 140 ms (`GROUP_IN`) | ease-out cubic | mock-up "Filter results", its second half: the old results are not kept to fade out |
| Tune drawer | structural | More → Tune | top, opacity | +28, 0 → 0, 1 | 160 ms (`DIM`) | decelerate | Settings `dialog_sheet` |
| Menu | focus travel | More, Sort, a right click | opacity | 0 → 1 | 160 ms (`CHIP_FADE`) | ease-out cubic | mock-up "Menu" |
| Notice chip | structural | "Hades closed", an error | opacity | 0 → 1; stays; 1 → 0 | 160 ms in (`CHIP_FADE`), 1800 ms (`NOTICE`, not scaled), 160 ms out | ease-out cubic | Settings `note` `settings.rs:1650`; Markup `chips.rs:15-28` for the way out; `M:` "Chips only fade" |
| Number | data | a sample | text | old → new, in figures of one width | 0 ms | – | AGENTS.md rule 7: text is not formatted on every frame. The fill beside it carries the change |
| Sparkline | data | a sample | path | one sample to the left | 0 ms | – | mock-up "Sparkline": none, as the shell's top bar. See below |

## What does not move, and why

- **Numbers** step. A number that counts up is shaped again on every frame
  (AGENTS.md, rule 7); the fill beside it pours instead.
- **Sparklines and the Graphs' bars** step with the sample, as the mock-up
  specifies and the shell's top bar does. `Live` could glide them the way it
  pours a fill; that is not built.
- **A row that comes** (an app opened while Tasks shows) and **"Show N
  more"** appear at once: the island grows and the rows under it step down.
  Only a new order of the same rows moves them.
- **A process that ends** in the Processes list steps out: the list churns,
  and a row that fades for each exit would answer no input.
- **The lifted row does not grow** to 1.03: GPUI scales images and what a
  canvas paints, not elements (`denial-look-gpui/src/motion.rs`); Messages
  lifts with the shadow alone, and so does Tasks.
- **No haptic pulse** at a swipe's rubber end: GPUI gives no haptics.
- **The desk's nav mark** steps. Settings fades it between rows
  (`home.rs:149`); here the page's own fade and rise show the change.

## Takes

`denial-tasks --shot <shape> play-<move>` acts one move out on the paths a
finger or a sample takes (`src/app/shots.rs`): `launch`, `tabs`, `measure`,
`swipe`, `sheet`, `lift`, `confirm`, `notice`, `filter`, `menu`, `tune`,
`live`. Recorded on aka against a headless Sway output at 608 × 1344 lp,
60 fps, release build; each duration is the run of frames that differ from
the one before. A decelerating move's last frames change less than a pixel,
so a run reads a little shorter than its tween.

| Move | Table | Measured |
|---|---|---|
| Launch, six islands on screen | 120 + 5 × 45 + 380 = 725 ms | 633 ms |
| Tab change, phone | 300 ms | 317, 333, 317 ms |
| Tab change, phone in landscape | 300 ms | 333, 300, 317 ms |
| Tab change, desk | 160 + 240, 18 more per island | 383, 417, 417 ms |
| Measure change (marker, rows, fills) | 300 ms; the pour settles in about 350 ms | 317, 317, 333 ms |
| Swipe let go, back to rest | spring BOUNCY, past its end once | about 300 ms (filmstrip, 33 ms cells) |
| Row going | 150 + 240 = 390 ms | 367 ms |
| Detail sheet in | 300 ms | 267 ms |
| Detail sheet out | 160 ms | 167 ms |
| Side sheet in, out (desk) | 240 ms, 160 ms | 183 ms, 183 ms |
| Long press | dim 160 ms; actions from 140 to 280 ms | 100 ms, then 117 ms, ending at 283 ms |
| Confirm sheet | 160 ms | 117 ms |
| Tune drawer | 160 ms | 117 ms |
| Menu | 160 ms | 83 ms |
| Filter results | 140 ms | 167, 150, 167, 117 ms |
| Notice chip | in 160, stays 1800, out 160 ms | in and out 67 ms each, 1966 ms apart |
| A sample's pour (`play-live`) | spring level | 50 to 150 ms seen at this size; 1 page frame per sample |
| Reduced motion (scale 0), tab changes | one frame | 17 ms each |

A run that reads shorter than its tween ends in frames that change less
than the measure sees: a fade's or a decelerating move's last tenth. None
reads longer than its tween by more than two frames (33 ms).
