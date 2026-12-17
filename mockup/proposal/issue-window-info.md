[Feature Request] Control socket: a read-only `windows.get` (window → pid, paused windows, idle inhibitors, current game)

## Environment

- Denial 0.7.3 (`main` bff99b71), mobile shell on the panel, desktop shell on a monitor, Arch aarch64 packages on NixOS
- Nubia RedMagic 11 Pro (NX809J, SM8850), panel 1216 × 2688 at scale 2

## What happens

An app cannot learn what Denial already knows about its windows:

- which pid owns which window (deniald logs it: `game: fullscreen window in focus … pid=…`, `frame_timeline.rs` `update_game`);
- which minimized phone windows get no frame callbacks (`wayland_frontend/minimized.rs`);
- who holds the screen awake (`idle_inhibit.rs`, the portal's inhibits, Caffeine);
- which window Denial treats as the game, and the thread floors it sets (`cpu_scheduling::game_floors`).

A task manager (denialwm/denial-apps#11) needs exactly these to show apps by window, mark "Paused" and "Keeps the screen on", and say why a game keeps its CPU up. Today it can only guess from `/proc`.

## Request

A read-only method on the per-user control socket (`docs/DENIALCTL.md`), plus `denialctl windows [--json]`:

```json
{"version":1,"id":7,"method":"windows.get"}
```

```json
{"windows":[{"id":"17","pid":42,"app_id":"org.game","title":"Game","output":"DSI-1",
             "focused":true,"fullscreen":true,"minimized":false,"paused":false}],
 "idle_inhibitors":[{"pid":42,"window":"17","why":"wayland"}],
 "game":{"window":"17","pid":42,"floors":[{"tid":55,"util_min":512}]}}
```

- Computed on request, no per-frame work.
- `paused` is the real frame-callback policy, not just "minimized".
- No close method: anything with the session socket could then dismiss other apps' windows. A polite close for task managers may want its own, narrower path.

I run this on my fork (recompithecus/denial `local/window-info`, three commits: a behaviour-neutral split of `output_control.rs`, `denialctl.rs` and the timeline tests; the method; then the inspection kept apart from the idle policy, with only a read-only accessor added to `idle_inhibit.rs`). It merges cleanly onto `main`, and the compositor tests pass. On my phone it reports, for example, Chromium focused and holding a Wayland inhibitor, and a minimized app window as paused. Happy to describe it in more detail if useful.
