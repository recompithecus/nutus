# Task manager — build contract (workflow task-manager-build)

Approved mock-up: /tmp/asama-procmock (README.md, BRIEF.md, SKILL-ALIGN.md, CONTEXT.md, site/plan.js,
site/plan.test.mjs, shots/skill/after-*.png, shots/graph-gap/*.png). Live: http://desk.example-tailnet.ts.net:8626/
Upstream proposal: https://github.com/denialwm/denial-apps/issues/11

Rules for everyone: read ~/.agents/skills/denial-design/SKILL.md first (docs vs code → follow upstream's apps).
Rust files < 1,500 lines, functions < 150, test modules in sibling files past 200 lines. No builds/tests on zao or
asama: `cargo test`/`cargo check` run on aka over SSH (`ssh user@build-host`, copy the tree to /tmp/<name> there) under
`timeout` (about 3x normal). Nix builds go to fleet builders (zao has max-jobs 0; never override). Commit with
author "Example Person <person@example.com>". Do not push; the parent pushes at the Deploy stop.

## 1. Behaviour (what Simon sees) — the mock-up is the spec

- **Apps** (default view): islands Open apps (by window), Android (Droidloom), Background (services with a user
  face: Korri, Syncthing, your session…; 3 rows + "Show N more"), System (deniald as "Denial", systemd and daemons,
  kernel threads; 3 + more). Row: tile (app icon if the desktop entry has one, else initial on `palette::avatar`),
  name, one Denial fact line, meter by the value (48×4 track, hides when row < 300 units), value.
  Measure: CPU / Memory / GPU / Battery (battery "about", estimate = CPU+GPU time share since unplugged).
  CPU is share of the whole phone (Hades 25%, "2.0 cores" in detail). Re-sort every 3 s, hold order 2 s after touch.
- **Facts on a row** (one, priority): Game + CPU floor ("Game, Denial keeps its CPU up"); Paused ("Paused in
  background", or "Paused, still using CPU" when > 1%); Keeps the screen on; else "<kind>, N processes".
- **Processes**: tree (siblings ranked by subtree CPU) or flat sorted list; filter, sort, signal (TERM/KILL/STOP/
  CONT/HUP), nice; virtual list (`island_list`).
- **Graphs**: CPU (90 s spark, two core clusters 6+2, temp), Memory (apps/cache bar, swap), GPU, Battery (W, time
  left, temp). Sensors' meter island spacing (p 16, gap 10, graph +6). Accent for data marks as Sensors does.
- **Detail**: modal sheet (`modal_sheet`) on phone; side panel on desk. Stat panel (CPU/cores, Memory, GPU, Battery
  about), 90 s CPU graph, facts (floor text, "Runs as <user>", "Unit <name>" breaking at - and .), Processes (N,
  Show all), Command (Show all, Copy), one action: Close (→ Force close after 5 s while still running), End game
  session (Korri), Stop service (systemd unit). Confirm = Messages `confirm_sheet` style with consequence text and a
  named destructive verb; other users' processes show "Denial asks for your password first" and go through Polkit.
- **Filter**: top bar becomes the field (Calls pattern); results in islands "Apps · N", "Processes · N";
  layout from keyboard height only (`denial_keyboard_inset_v1`).
- **Phone gestures**: tap → detail; swipe left reveal Close at 35%, commit at 70%, 32 lp dead zone at side edges
  (shell Back strip); game/Denial/system rows stop at the reveal; long-press 400 ms → actions; drag sheet down closes.
- **Desk** (≥ 800 units wide): Settings' `wide_layout`: 320 list (filter field + More on top; view rows Apps /
  Processes / Graphs with live summaries), page centred ≤ 960, `wide_scroll` gap INSET; Graphs page gap ISLAND_GAP.
  Dense table rows 30, columns Name, CPU, Memory, GPU, Battery estimate, State, User (drop order: User first).
  Keys: ↑↓ j k, PgUp/PgDn, Home/End, Enter, / F3 Ctrl+F, > < F6 sort, t F5 tree, Tab, Delete close,
  Shift+Delete / K / F9 force close, F7/F8 nice, Space mark, H show/hide others' processes, ? keys sheet, Escape.
- **States**: loading (skeleton rows), no access to other users' processes (rows shown, actions go to Polkit),
  no apps open (centred empty state), Denial API unavailable (window facts hidden; grouping falls back to
  process tree + desktop entries; a quiet note in More: "Window details need a newer Denial").
- Quick tile (text only: "Hades 25%" / "CPU 38% Memory 50%") and dashboard card (top 3 + Open): build only if the
  denial-apps plugin API supports them without a Denial SDK change; otherwise record as follow-up.

## 2. Layout policy

Port site/plan.js to `apps/tasks/src/plan.rs` as a pure `plan(width, height, tune) -> Plan` in app units, with
named constants; port site/plan.test.mjs to `plan_tests.rs` (every boundary ±1). App units per SKILL-ALIGN.md
(`APP_ZOOM` 0.9 × apps.scale; Denial applies apps.scale itself).

## 3. Crate interface (owned by `data`, consumed by `ui`)

Crate `libraries/denial-procs` (package `denial-procs`), no GPUI dependency.

```rust
pub trait Source: Send + 'static {
    /// One sample. Cheap enough at 1 Hz on asama (< 2% of one core).
    fn sample(&mut self) -> Result<Sample, SourceError>;
}
pub struct Sample { pub at: Instant, pub system: System, pub groups: Vec<Group>, pub procs: Vec<Proc>,
                    pub denial: DenialState /* Available{..} | Unavailable */ }
pub struct System { cpu: f32 /*0..1 phone*/, cores: Vec<CoreLoad>, mem_used/cache/total, swap_used/total,
                    gpu: Option<f32>, battery: Option<Battery{percent, watts, time_left, temp}>, temp_cpu, load: [f32;3],
                    threads: u32 }
pub struct Group { id: GroupId, kind: Kind /*App|Game|Android|Background|System*/, name, app_id: Option<String>,
                   icon: Option<PathBuf>, pids: Vec<Pid>, unit: Option<String>, user: String,
                   cpu: f32, mem: u64, gpu: Option<f32>, battery_est: Option<f32>, facts: Facts }
pub struct Facts { paused: bool, keeps_awake: Option<String /*why*/>, game_floor: Option<Floor>, korri: bool }
pub struct Proc { pid, ppid, user, uid, nice, state, cpu: f32, rss: u64, threads: u32, name, cmdline: Vec<String> }
pub enum Action { Close(GroupId), ForceClose(GroupId), EndGame(GroupId), StopUnit(String),
                  Signal(Pid, Signal), Nice(Pid, i32) }
pub trait Actions { fn run(&mut self, a: Action) -> Result<Outcome, ActionError>; } // NeedsAuth → Polkit path
pub mod fake;   // FakeSource: seeded, deterministic, shaped like data/snapshot.txt (Hades/Korri, Droidloom, Chromium…)
```

Field names may be refined by `data`; the shape (one `Sample` per tick, groups + procs + denial state, an
`Actions` trait, a deterministic fake) is fixed. `data` commits the trait and `fake` FIRST (commit 1) so `ui`
can rebase onto it.

- Grouping: Denial API windows (pid → window/app-id) first; Korri: processes under `korri-game-*.service`
  in `korri-games.slice` (cgroup path) → one Game group named from the session (Korri's metadata if readable,
  else the unit's main process); Droidloom: descendants of the container init, named by Android package label
  where readable (else package name, never the truncated kernel comm); services: systemd unit from cgroup;
  else System.
- GPU: DRM fdinfo (`drm-engine-*`) per fd; if unreadable for a process, `None` (UI shows "–").
- Polkit: a small helper binary `denial-procs-helper` (pkexec-run or D-Bus activated like packages-service) with
  action ids `org.denialwm.tasks.signal` / `.nice`; policy file shipped. Close = xdg_toplevel close via the
  Denial API if available, else SIGTERM to the group's leader; Force close = SIGKILL to the group.

## 4. Denial API (owned by `api`, on recompithecus/denial `local/window-info`)

Decision (guess): extend the existing per-user control socket (`denialctl`, docs/DENIALCTL.md; apps get
`DENIAL_SOCKET`) with a read-only `windows` request, plus `denialctl windows [--json]`. JSON:

```json
{ "windows": [ { "id": "...", "pid": 1234, "app_id": "org.foo", "title": "...", "output": "DSI-1",
                 "focused": true, "fullscreen": false, "minimized": true, "paused": true } ],
  "idle_inhibitors": [ { "pid": 1234, "window": "...", "why": "wayland|portal|media|caffeine" } ],
  "game": { "window": "...", "pid": 902991, "floors": [ { "cpu": 6, "min_khz": 2400000 } ] } | null }
```

`paused` = Denial withholds frame callbacks (minimized phone window). Optionally a `close <window-id>` request
(polite xdg close) — only if it fits the socket's security model. Tests in the compositor's style; update
docs/DENIALCTL.md. The app must work without it (Unavailable state).

## 5. Out of scope

Denial SDK quick-tile changes; upstream PRs; Nix/mountainous changes (Deploy stage does them).

## 6. Proof each side gives

- data: unit tests for parsers (/proc stat/status/cgroup, fdinfo), grouping on fixture trees copied from
  /tmp/asama-procmock/data/snapshot.txt, fake determinism; `cargo test -p denial-procs` on aka.
- ui: plan_tests (all mock-up boundaries), state/model tests, screenshots of the running app with FakeSource at
  608×1344, 1344×608 and 1440×900 lp (via the app's own `--shot`-style mode if Markup's `shots.rs` pattern fits,
  run on aka with a headless/offscreen backend if available; else describe what blocked it) compared with the
  mock-up shots; `cargo test -p tasks` on aka.
- api: compositor unit tests for the new request and the JSON; `cargo test` for the touched crates on aka.

## 7. Review round 1 amendments (parent, binding)

- Game floors are per thread: `floors: [{ "tid": u32, "util_min": 0..1024 }]` (Denial controls thread
  utilization floors, not core frequencies). No `close` request on the socket (security); Close = SIGTERM.
- Consumer socket deadline must exceed the slowest server path (portal 250 ms): use ≥ 750 ms, off the UI thread.
- Display grouping ≠ destructive target. Every destructive Action carries the exact confirmed identities
  `(pid, start_time, uid)` captured at confirm time; the executor re-verifies each via pidfd and refuses
  changed ones. Force close targets only processes the group owns for killing (the app's own process tree,
  same uid, never the compositor, never separate Korri services or other users' processes unless the action
  is explicitly EndGame/StopUnit through their proper manager).
- Password warning and Polkit routing are decided over ALL targets; another user's user-service goes through
  that user's manager (or Polkit helper), never the system manager.
- One row per window even when windows share a pid; Android package grouping runs before window ancestry.
