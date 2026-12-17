# Tasks

`cargo run -p tasks` starts `denial-tasks`. Use the denialwm/gpui and
Phonewave checkouts beside denial-apps, as for Packages. Install the desktop
entry in `share/applications` and the launcher PNG (an original trend-line
drawing) in `share/icons/hicolor/512x512/apps`.

Run as the session user. For privileged changes install the helper and
Polkit policy as described in [denial-procs](../../libraries/denial-procs/README.md).
The worker submits a confirmed action against the sample the user saw, and
retries `NeedsAuth` on that same source before sampling again. Readings pause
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
`one`, `noaccess`, `offline` or `stress`. For the approved 1.25 apps scale,
use headless Sway outputs of 486×1075, 1075×486 and 1152×720 respectively,
then `grim -s 1.25`. The status and keyboard belong to the shell, not Tasks.
