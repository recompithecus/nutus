# Tasks

`cargo run -p tasks` starts `denial-tasks`. Use the denialwm/gpui and
Phonewave checkouts beside denial-apps, as for Packages. Install the desktop
entry in `share/applications` and the launcher PNG
in `share/icons/hicolor/512x512/apps`.

Run as the session user. For privileged changes install the helper and
Polkit policy as described in [denial-procs](../../libraries/denial-procs/README.md).
The dialog freezes the target list (PID, start time and UID). The worker
submits those identities and retries `NeedsAuth` with the same list. Readings pause
while the system agent prompts. The battery estimate starts at unplug or
sampler start, whichever was later. It does not measure power directly.

The tab bar is Packages': anchored, `TAB_BAR` of tabs over the gesture zone.
Its tabs stand on the shell's own zone, 37 lp of the screen: denial-look's
`GESTURE_INSET` is 37 lp of the window, and Denial draws the window larger by
`apps.scale`, so at 1.25 the tabs come down by the difference and the bar
keeps its height.

Tap a row, or double-click or press Enter on a desk, for details. Hold or
right-click for actions. More → Keys lists shortcuts. Per-process signals and
priority changes are also in the process detail menu.

`cargo test -p tasks` covers the pure layout and sample-to-row model. For
visual checks `denial-tasks --shot portrait apps` opens a read-only window
with 90 samples from FakeSource. The compositor or a Wayland capture tool
saves the image. Use `portrait`, `landscape` or `desk`, then a scene:

| Scene | Shows |
|---|---|
| `apps`, `memory`, `gpu`, `battery` | the Apps view ranked by that measure |
| `processes`, `sorted` | the process tree, or the sorted list |
| `graphs` | the Graphs view |
| `detail`, `process` | the detail of the first app, or of the first process |
| `confirm`, `noaccess` | the confirmation; over the detail, with other users' command lines unreadable |
| `filter` | results for "telegram" |
| `more`, `sort`, `actions`, `keys`, `tune` | each menu and Tune |
| `more-processes`, `more-graphs`, `keys-processes` | More and Keys on the other views: the tree's switch and key show on Processes alone |
| `closing`, `swipe`, `notice` | a close under way and one not closing; a revealed Close; an error notice |
| `android` | Android rows without a GPU share, as a phone's sampler gives them (see denial-procs) |
| `twins` | open rows as asama showed them: two windows of one process, two Markup windows titled alike, Tasks itself |
| `loading`, `empty`, `one`, `offline`, `stress` | no sample yet; no groups; one group; no Denial API; a 160-letter name and a value past the phone's total |

A scene named `play-…` acts one move out for a recording instead of holding
still: `play-launch`, `play-tabs`, `play-measure`, `play-swipe`, `play-sheet`,
`play-lift`, `play-confirm`, `play-notice`, `play-filter`, `play-menu`,
`play-tune` and `play-live` (a sample a second). [MOTION.md](MOTION.md) has
every move with its timing and the upstream app it is taken from, and what
was measured from those recordings.

For the approved 1.25 apps scale, use a headless Sway output at scale 2.5:
`mode 1216x2688` for the phone (608×1344 lp), `2688x1216` for landscape and
`2880x1800` for a desk (1440×900 lp). One app unit is then 2.25 px, as in the
mock-up's 2x shots, and `grim` saves the output as it is. The status strip
and the keyboard belong to the shell, not Tasks.

More → Tune adjusts sampling and sorting intervals, gesture thresholds, the
force-close delay, row height, meter style, graph duration, table width,
inline graph width and desk page placement. Changes last for this run.
Copy exports JSON. Reset restores the approved defaults.

## Phone build

Run `apps/tasks/build-phone` from the workspace root in the Phonewave
`denial-apps` build environment (Arch Linux ARM sysroot). It builds both
binaries in `target/aarch64-unknown-linux-gnu/release/`. Package them under
`/usr/lib/denial-apps/` with the desktop file, icon and policy above. Put
`denial-tasks` on PATH. Once the Phonewave recipe includes those files,
`phonewave/tools/phone-install HOST denial-apps` installs the package.

The icon reuses Sensors' cropped 256-unit drawing of Yaru `system-monitor-app`
(ubuntu/yaru `7f18973e`, rendered at 512 px with `rsvg-convert`, as in the
root README). A +54° hue shift distinguishes Tasks. The icon retains
[CC BY-SA 4.0](../../LICENSES/CC-BY-SA-4.0.txt).

Quick tile and dashboard card are follow-ups: denial-plugins manages shell
plugins, but offers no app-side tile or card registration API.
