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

Tap a row, or double-click or press Enter on a desk, for details. Hold or
right-click for actions. More → Keys lists shortcuts. Per-process signals and
priority changes are also in the process detail menu.

`cargo test -p tasks` covers the pure layout and sample-to-row model. For
visual checks `denial-tasks --shot portrait apps` opens a read-only window
with 90 samples from FakeSource. The compositor or a Wayland capture tool
saves the image. Use `portrait`, `landscape` or `desk`, then `apps`,
`processes`, `graphs`, `detail`, `confirm`, `filter`, `loading`, `empty`,
`one`, `noaccess`, `offline`, `tune` or `stress`. For the approved 1.25 apps scale,
use headless Sway outputs of 486×1075, 1075×486 and 1152×720 respectively,
then `grim -s 1.2511` for the phone (rounding to whole pixels) or `grim -s 1.25` for desk. The status and keyboard belong to the shell, not Tasks.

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
