# denial-procs

`ProcSource::new()` reads Linux counters and Denial’s user control socket.
Call `Source::sample()` on a worker once per second. The first sample sets
CPU and GPU baselines. Metadata and DRM file lists refresh on process start,
name change, and every 30 ticks. Desktop entries, users and sensor paths
refresh every 300 ticks. `fake::FakeSource::new(seed)` needs no system access.

Memory is bytes. CPU is a fraction of all cores, GPU the summed readable DRM
engine time divided by elapsed time, capped at 1. Missing GPU data is not
zero. Battery share estimates each group’s CPU core-seconds plus GPU seconds
since the last observed charge or sampler start, whichever came later. It
does not estimate display, radio or idle power.

Run `Actions::run` on the sampled `ProcSource`. On `Outcome::NeedsAuth`,
call `source.run_authorized(action)` after confirmation, **before sampling
again**. Both operations block. `systemctl` asks systemd to stop services,
including Korri game sessions. For signals and nice, `pkexec` runs the helper
with a verb, a number, then `pid:start_ticks:uid` for each target. It checks
process identity again after authentication. Signals use pidfds. Linux only
accepts a numeric PID for setpriority, so a small race remains for nice.

Build `cargo build --release -p denial-procs --bin denial-procs-helper`.
Install the root-owned executable (0755, **not setuid**) at
`/usr/lib/denial-apps/denial-procs-helper` and `packaging/org.denialwm.tasks.policy`
in `/usr/share/polkit-1/actions/`. For a different immutable install path,
set `DENIAL_PROCS_HELPER` when compiling the client and use that same absolute
path in both `org.freedesktop.policykit.exec.path` annotations. The session
needs a Polkit agent and `pkexec` and `systemctl` on PATH.
