## Environment

- Denial 0.7.3 (`main` bff99b71), mobile shell on the panel and the desktop shell on a 2880 × 1800 monitor, Arch aarch64 packages on NixOS
- denial-apps 364d2bf
- Nubia RedMagic 11 Pro (NX809J, SM8850, Adreno 840), panel 1216 × 2688 at scale 2 (608 × 1344 lp), `apps.scale` 1.25

## What happens

The shell shows load for the whole system only. `ShellTelemetryServices` (`packages/denial_flutter_sdk/lib/services.dart`) gives battery, a CPU `LoadSeries`, `List<GpuLoad>` and the clock, and the desktop top bar draws them. Nothing shows which app uses the CPU, memory or GPU, and nothing closes an app that will not close.

- On the phone today the only way to find out is a terminal (`htop`, `btop`). Neither fits a 608 lp touch screen, and neither knows Denial's windows.
- Denial already knows things a generic monitor cannot: which window belongs to which pid (deniald logs `game: fullscreen window in focus … pid=…`), which minimized phone windows it has stopped sending frames to, and which game holds a CPU floor (`cpu_scheduling::game_started`, `game_floors`).
- On my phone right now: a game under Korri at 2 cores and 3.3 GB, about 70 Android processes in a Droidloom container, Chromium, and the system services. A terminal list of 555 processes does not say which of these is "an app".

I searched both repositories for "task manager", "process monitor" and "system monitor" and found no issue.

## Request

A **Task manager** app in denial-apps, built on denial-look and denial-look-gpui like Settings, Packages and Sensors. One app with one layout that follows the window's width and height; on the phone it reads like Packages, on the desk like Settings' wide layout.

![Apps on the phone, 608 × 1344 lp](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-apps.png)

**Apps first.** The main view lists open apps, grouped by window, then the Android container, then background services and the system:

- One row per app: its tile, its name, one Denial fact, its share of the phone, and a small meter by the value.
- The measure switches between CPU, memory, GPU and battery (battery as an estimate, because Linux does not measure it per app).
- Denial facts on the row: **Paused** (minimized, no frame callbacks; with a warning when it still uses CPU), **Keeps the screen on** (an idle inhibitor or media), **Game, Denial keeps its CPU up** (the current game and its floor).
- Swipe left to close an app politely. If it is still running after 5 s, Force close appears.

![Detail sheet](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-detail.png)

**Details** open as a modal sheet: CPU in cores, memory, GPU, a 90 s graph, the facts, the process list and the command. The action matches the row: Close / Force close, End game session (for a Korri game), or Stop service. Another user's processes go through the Polkit agent that denial-apps already ships.

**Processes second.** A full tree of every process with sort, filter, signal and nice, for when the app view is not enough.

![Desk, 1440 × 900 lp](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/desk-apps.png)

**On the desk** the same app takes Settings' wide layout: a 320 list with the filter and the views (with live summaries), and a centred page with a dense sortable table. Keys follow htop: `/` filter, `>` sort, `t` tree, `Enter` details, `K` / F9 force close, F7 / F8 nice.

**A glanceable extra.** A quick-settings tile (text only, as `QuickTileState` allows today) and a desktop dashboard card with the top three apps.

## What it would need from Denial

A small read API, so the app does not scrape logs:

1. window → pid (and app-id) for every mapped window;
2. which windows Denial has paused (minimized, no frame callbacks);
3. idle inhibitors and their owners;
4. the current game: its window, pid and CPU floors.

Everything else (per-process CPU, memory, GPU from DRM fdinfo, the tree) comes from `/proc` and needs nothing from Denial.

## Mock-up

The images are from a clickable mock-up built to denial-look's tokens and the denial-apps components (Packages rows, Settings' wide layout, Sensors' graphs, `modal_sheet`), with live data shaped like my phone's. More views: [process tree](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-processes.png), [filter with the split keyboard](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-landscape-filter.png), [confirm](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-confirm.png), [graphs](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/phone-graphs.png), [desk details](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/desk-detail.png), [tile and card](https://raw.githubusercontent.com/recompithecus/nutus/080741b20c59a2bd688756e929775200f1ea4def/tile-and-card.png).

Open questions I would like your view on:

- Should this be its own app, or a page in Settings?
- Should the window → pid API be a Wayland protocol (like `denial_keyboard_inset_v1`) or part of `denialctl`?
