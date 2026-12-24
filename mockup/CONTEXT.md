# asama process manager — mock-up context (PROTOTYPE, throwaway)

> **Simon's standing rule: follow ~/.agents/skills/denial-design/SKILL.md (read it first).**
> Read upstream's sources fresh. When the docs and the code disagree, follow what upstream's own
> apps do (check the apps in denial-apps `apps/*`; today that is the denial-look code). Before adding
> a component, a hard-coded number, or a radius that does not nest, find the token, the library
> component, or an app that already does it. Do not ask Simon which source to follow. Record each
> doc-vs-code conflict for an upstream issue. (Superseded: an earlier version of this note, 2026-12-16
> round 5, made the docs win; that was wrong.)

Owner: Simon. Device: `asama`, his phone running the Denial Wayland shell.
This file is the full brief for every agent on this track. Read all of it.

## Goal
A **Denial-first process manager / system monitor** in the spirit of btop/htop,
that looks and behaves like a Denial app (denial-apps house style). One app, one
layout function `plan(width, height)`. It must work:
- on the phone: touch, portrait (about 405x896 lp) and landscape (about 896x405 lp),
  with a **split on-screen keyboard** in landscape;
- docked on a 2880x1800 monitor at scale 2 (1440x900 lp desktop), mouse + keyboard.
No two apps, no "mode" switch, no terminal TUI.

Right now we only build a **high-fidelity mock-up** Simon judges by touch on the
phone. No production code until he approves it.

## Direction to start from (opinion; the creative director may improve it)
- Apps first, processes second. Main view: open apps grouped by window, with CPU,
  memory, GPU and battery share, plus **Force close**. A "Processes" view gives the
  full htop-style tree with sort, filter, signal and nice.
- Denial-specific facts to surface: which apps Denial has **frozen** in the
  background; which apps **hold the screen awake** (idle inhibits, Caffeine,
  media); **game CPU floors**; **Korri** and **Droidloom** sessions as groups.
- Phone: list with swipe-to-close and detail sheets, reachable by thumb, no
  hover-only controls.
- Desk: sortable dense table, htop-like keys (F3/`/` filter, F6/`>` sort, F9/`k`
  kill, F7/F8 nice, `t` tree, arrows/jk, Enter detail), graphs like btop.
- Glanceable extra: a quick-settings tile or dashboard card with top consumers
  (a Denial plugin could provide it).

## Skills to follow (read them)
- ~/.agents/skills/frontend-design/SKILL.md — **product mode**. Denial and
  denial-look are the baseline voice. Flourish only where it earns its place.
  No saturated corporate blue. Write the eye-flow table; check where the eye lands first.
- ~/.agents/skills/intrinsic-design/SKILL.md — layout is a pure function of w,h;
  nothing becomes unreachable; render the ladder by executing `plan`.
- ~/.agents/skills/motion-mockup/SKILL.md — motion spec table in DIRECTION.md,
  `window.seek(t)`, takes + filmstrip for structural moves.
- ~/.agents/skills/prototype/SKILL.md — throwaway, marked PROTOTYPE.

## Simon's theme (verified from mountainous origin/cairn
`lib/nx809j/system/denial/settings-defaults.json`, copy at `data/settings-defaults.json`)
- Dark scheme (`preferDark`), `transparencyMode: "off"`, extraDim true.
- Custom accent `customAccentColor: 4291869951` = 0xFFD0BCFF → **#D0BCFF** (soft lavender).
- `interfaceCornerRadiusScale: 1.2`, `windowCornerRadiusScale: 0.5`, liquidAnimations on,
  `durationScale: 1.0`, `panelTravel: 32`.

## Baseline code to copy tokens from (product mode)
- denial-apps clone: /tmp/da (github.com/denialwm/denial-apps, HEAD 364d2bf).
  - `libraries/denial-look/src/lib.rs`: Palette DARK/LIGHT, DESTRUCTIVE 0xD2453B,
    motion timings (LAUNCH 380, IN 240, OUT 160, SLIDE 300, LIFT 120, APPEAR 240,
    VANISH 150, SHAKE 480…), mobile layout tokens (CONTENT_EDGE 12, ISLAND_GAP 10,
    TOUCH 48, GROUP_HEIGHT 56, TAB_BAR 52, CHIP_TEXT 12, APP_ZOOM 0.9, INSET 6,
    CONTROL_FILL .08, PRESSED_FILL .16, HOVER_FILL .05), springs in spring.rs.
  - `libraries/denial-look-gpui`: island, glass group, chip, text field, icons,
    motion, `island_list` (the virtual list every screen scrolls with).
  - Read README.md, apps/sensors and apps/packages for the house style, and
    apps/settings for how one app adapts between phone and desk.
- Denial shell clone: /tmp/denial-up (github.com/denialwm/denial, HEAD bff99b71).
  `packages/denial_flutter_sdk/lib/services.dart` → `ShellTelemetryServices`
  (battery, CPU `LoadSeries`, `List<GpuLoad>`, clock); models in
  `packages/denial_flutter_sdk/lib/src/models/system_telemetry.dart` and
  `src/state/system_telemetry_model.dart`. The desktop top bar uses them; its
  graphs are the look to match for live graphs. Quick-settings tiles live in the
  dart_shell; look there for the tile shape.

## Real data from asama (verified 2026-12-16, read-only ssh; full dump in `data/snapshot.txt`)
- SM8850, 8 cores: cpu0-5 max 3.63 GHz, cpu6-7 max 4.61 GHz. Load 2.93/2.85/1.86.
- RAM 22.1 GiB total, ~11.1 GiB available, swap 11.1 GiB (zram), ~2788 threads, ~400+ processes.
- Running now: **Hades.exe** (user `korri`, 203% CPU, 2.3 GiB RSS, 44 threads) under
  Korri: korri-game-<id>.service → hades-fill → steam-engine-session → srt-bwrap →
  proton → wineserver, winedevice.exe, explorer.exe, steam.exe; korri-steam-host
  (1.9%, 290 MiB); nested `sway` (user korri, 2.6%); korri-shell; korrid (3.2%,
  660 MiB); korri-game-audio pipewire-pulse.
- Denial: `deniald` (simon, nice -10, 2.5%, 270 MiB). deniald logs
  `game: fullscreen window in focus ... pid=902991` (the korri sway) — Denial maps
  window → pid.
- Chromium (simon): Forgerie web app `--app=https://forgerie...`, renderers 9–80% CPU,
  ~600 MiB each, GPU process.
- **Droidloom** (Android container, parent `main` pid 824969): system_server,
  com.google.android.gms (670 MiB), Outlook, Teams (nice -19), Signal
  (org.thoughtcrime.securesms), Play Store, Maps, Telegram, .droidloom.home,
  droidloom.ime, surfaceflinger, a game `digital.ballxpit`.
- System: steinerd (sensors), tailscaled, NetworkManager, pipewire/wireplumber
  (nice -11), syncthing (nice 11), beszel-agent, inputplumber, korri-inputd, geoclue,
  nx809j-privacy, nx809j-sleep, systemd-*, kworkers.
- Inhibitors today: deniald holds handle-power-key (block), shutdown/sleep (delay);
  ModemManager, NetworkManager, rtkit sleep delays. No frozen cgroups right now
  (invent plausible ones for the mock: e.g. Telegram and Maps frozen in background).
- Users seen: simon (1000), korri, korrid, korri-shell, root, Android app uids 10xxx.

## Mobbin references (searched 2026-12-16; cite by link)
- [AllTrails share breakdown](https://mobbin.com/screens/241d8a5a-e903-4ef5-9125-f6bc0fcb6fb9?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): one stacked share bar over a list with % and absolute value per row. Good for "share of CPU/battery".
- [Tines monitoring](https://mobbin.com/screens/9baaf4f6-941d-403d-95fa-4bcf8f0ccafa?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): live chart left, ranked table right with a sorted-column arrow.
- [Searchable site table](https://mobbin.com/screens/4f0a306a-43b2-412c-891c-509f0d24df18?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): search field with count above a dense table, sort arrows on headers.
- [Snowflake performance explorer](https://mobbin.com/screens/fc035908-b904-44a1-9e13-8559a7e7988e?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): detail opens as a side sheet over the table on desktop, chart plus breakdown.
- [N26 cancel confirm](https://mobbin.com/screens/c3ac4060-ea05-487a-96d7-2182b1a3c924?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): bottom-sheet confirm with consequence text, "Go back" and a named destructive button.
- [stoic. entry sheet](https://mobbin.com/screens/2a9de93f-7f51-4ce1-92a3-c8017f46d323?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): detail sheet with stat tiles and a destructive pill at the end.
- [ChatGPT usage sheet](https://mobbin.com/screens/3201d836-d76d-492b-b361-c84dc936076c?utm_source=other&utm_medium=ai-assistant&utm_source_platform=mcp): grouped islands in a sheet with one usage bar.
The children may search Mobbin again if they have the tool (iOS/Android app management, battery screens, web dashboards).

## Serving
- Site root: /tmp/asama-procmock/site (served already, no-cache, by the parent's
  managed process `asama-procmock-8626-nocache`). URL:
  **http://desk.example-tailnet.ts.net:8626/**. Do not start another server on 8626.
  Do not use the managed-process `clear` action.
- Edits show on reload. Use `?v=` cache-busting on module imports anyway.

## Mock-up requirements
- Real page Simon opens on the phone, at true size. Real pointer events
  (swipe, long-press, drag, tap), plus keyboard on desk.
- Show: phone portrait, phone landscape, desk 2880x1800 (scale 2); apps view,
  process tree, detail sheet, force-close confirm, sort and filter (including with
  the split keyboard up in landscape), live graphs, and the tile or card.
- Plausible **live data** that updates (~1 s tick) so graphs move. Seeded, so
  `window.seek(t)` gives the same frame.
- On the phone the page fills the screen at true size (it IS the app). Add a way
  to preview the other shapes (a frame/size switch, `?w=&h=` or `?view=ladder`
  rendering `plan` at several sizes) so the desk layout can be judged at 1440x900 lp.
- A **Tune** panel with a **Copy** button that copies the tunable values as JSON;
  Simon pastes them back. See /tmp/split-osk-mock/tune.js for the house pattern.
- README.md in /tmp/asama-procmock listing views, keys, URL params.

## Rules
- Do not change asama. Read-only ssh (`ssh root@phone`) is allowed for data.
- No builds or tests on zao: run any `node` test on aka (`ssh user@build-host`) under `timeout`.
  Headless screenshots/takes with agent-browser on zao are fine (they are review, not builds).
- Files under 800 lines for JS/CSS/HTML; functions under 150 lines.
- Plain English in UI copy; sentence case; no ALL-CAPS labels.
