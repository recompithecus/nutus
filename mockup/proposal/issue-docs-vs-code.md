[Docs] MOBILE_APP_MATERIALS.md and GLASS_UI_DESIGN_SKILL.md disagree with denial-look and the apps

## Environment

- denial `main` bff99b71, denial-apps `main` 364d2bf
- Found while building a new app on denial-look (denialwm/denial-apps#11)

## What happens

The design documents name denial-look as their source, but quote different numbers than its code, and the shipped apps follow the code. A new app has to pick one. I followed the apps; these are the differences I hit.

**Phone (MOBILE_APP_MATERIALS.md vs `libraries/denial-look/src/lib.rs`)**

| Value | Doc | Code / apps |
|---|---|---|
| Gutter | 8 (M:82, "denial-look `INSET`") | `INSET = 6.0` (lib.rs:376); `ISLAND_GAP 10`, `CONTENT_EDGE 12` |
| Group radius at interface 24 | max(4, I − 8, 0.7 I) = 16.8 (M:85) | `group_radius` = 18 (lib.rs:567) |
| Minimum radius | 4 (M:85, G:246) | `MIN_RADIUS = 3.0` (lib.rs:384) |
| Floating edge / shadow | 0.75; y 6, blur 24 (M:91–92) | 0.5; y 4, blur 17 (lib.rs:137–139) |
| Backdrop blur | 40 (M:93) | 28 (lib.rs:147) |
| Status strip / gesture zone | 48 / 52 lp (M:118, M:124) | 34 / 37 lp ÷ `APP_ZOOM` (lib.rs:271–274) |
| Units | "1 dp is 225/160 lp, as dp() in Messages computes it" (M:77) | no `dp()` exists; apps use `zoom_app` (0.9) and Denial adds the apps scale |
| First island under the top group | a gutter (M:246) | `GROUP_HEIGHT + ISLAND_GAP 10` (lib.rs:315) |
| Bottom with the keyboard up | max(kb + 8, 52) (M:146) | `(kb + 6).max(41.1)` (lib.rs:309) |
| Row avatar | 46 (M:98) | Messages 42, Packages 40; `mobile::AVATAR 46` is unused by lists |
| Section label | 12, accent, uppercase (M:171) | Messages/Settings/Sensors agree; Packages `group_label` is 15 bold, sentence case |
| Confirmation | an island on the bars (M:123, M:196) | Messages `confirm_sheet` and Settings `dialog_sheet`: a full-width sheet from the window's edge |

**Desk (GLASS_UI_DESIGN_SKILL.md / APPLICATION_MATERIALS.md vs Settings' wide layout)**

| Value | Doc | Settings |
|---|---|---|
| Navigation | 216 sidebar card, 8 from the edges (G:287) | 320 list pane, no card (settings.rs:83) |
| Content width | 920, centred (G:298) | 960, centred (settings.rs:87, 2215) |
| Content padding | 24/32, top 28, bottom 32, cards 20 (G:297–300) | `wide_scroll`: `INSET` 6 |
| Page heading | yes (G:112, 352–356) | none; the list row names the page |
| Reveal gap | 36% (160–280), compact 32 (G:290–291; A:46–47 says 24) | none |
| Tab change / launch | contents fade 80 + 80, no first-build fade (G:327–336) | fade out 160, islands rise 240; launch rise |
| Cards | opaque, no shadow (G:121–128) | `island()` with the floating shadow |
| Corners | from the window radius 14: groups 6, cards 4 (G:240–277) | `group_radius` 18, `control_radius` 12, as on the phone |

**Code only (inferred, not measured):** `STATUS_STRIP` is 34 lp only at apps scale 1; `GESTURE_INSET` is a constant 41.1 units, so at apps scale 1.25 it is about 46 lp on screen, not the shell's 37.

## Request

Bring the documents in line with what the apps do (or the code in line with the documents), so a new app can follow one source. I am happy to check a revised table against my app.
