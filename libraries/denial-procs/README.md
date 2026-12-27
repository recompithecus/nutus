# denial-procs

`ProcSource::new()` reads Linux counters and Denial’s user control socket.
Call `Source::sample()` on a worker once per second. The first sample sets
CPU and GPU baselines. Metadata and DRM file lists refresh on process start,
name change, and every 30 ticks. Desktop entries, users and sensor paths
refresh every 300 ticks. `fake::FakeSource::new(seed)` needs no system access.

Memory is bytes. CPU is a fraction of all cores, GPU the summed readable DRM
engine time divided by elapsed time, capped at 1. Missing GPU data is not
zero. Battery share estimates each group’s CPU core-seconds plus GPU seconds
since the last observed unplug or sampler start, whichever came later.
`Battery::estimate_since` distinguishes `Unplugged` from `TasksStarted`.
Sysfs status alone gives no per-process history before sampling. A timestamp
alone cannot reconstruct that work. Two windows sharing a process tree split
its battery estimate. This does not estimate display, radio or idle power.

A row's name comes from the first of: its desktop entry (by the window's
or package's id, then by the entry's `Exec` program or the executable), its
window's title, its systemd unit (`pocket-reader.service`,
`app-<id>-<pid>.scope`), the executable without Nix's `.foo-wrapped`. The
kernel's process name is cut to 15 bytes, so it comes last and loses a
wrapper's dot and cut suffix. `Group::window` is the Denial window the row
stands for, with its title; rows without one are not open.

Droidloom shows Android windows from its `droidloom-wayland` bridge, with
the package as app_id. Such a window becomes the row of that package, so an
open Android app has `Group::window`. A package that neither the launcher
lists nor Denial shows a window for, and the container's own daemons, form
one `ANDROID_SYSTEM` group ("Android system") without action targets.

Android rows have no GPU reading (`None`, not 0). Apps run as their own uids
(10000 and up) in the host's user namespace, and Zygote's children, such as
`system_server`, are not dumpable. Linux lets only root or the owning uid
read `/proc/PID/fd` and `fdinfo`, so the session user cannot see their DRM
engine time. Root can: on asama `system_server` shows msm engine time. Giving
them a value needs a privileged reader, which this crate does not run.

Capture `group.action(force)` or `proc.target()` when constructing the confirmation.
Do not reconstruct it from a later sample. `Group::pids` is for display only.
Use `action.needs_auth(uid)` for the warning. `Close` sends SIGTERM to the
confirmed leader; `ForceClose` never expands the confirmed list. Services and
Korri sessions use only `StopUnit` and `EndGame`, even for a force gesture.
Run `Actions::run` on the sampled `ProcSource`. On `Outcome::NeedsAuth`,
call `source.run_authorized(action)` after confirmation, **before sampling
again**. Both operations block. `systemctl` asks systemd to stop services,
including Korri game sessions. For signals and nice, `pkexec` runs the helper
with a verb, a number, then `pid:start_ticks:uid` for each target. It checks
process identity again after authentication. Signals use pidfds. Linux only
accepts a numeric PID for setpriority. Checks immediately before and after
detect replacement but cannot undo a change during that syscall. Unit stops
are addressed by name in the owning manager. Systemd does not offer an atomic
identity check and stop, so a restart during authorization remains a risk.
When pkexec refuses or cannot ask (not authorized, dismissed, no agent, no
helper, not setuid, not installed), the error is `ActionError::Auth`, whose
text is a sentence to show as it is. The helper's own errors stay `Failed`.

Build `cargo build --release -p denial-procs --bin denial-procs-helper`.
Install the root-owned executable (0755, **not setuid**) at
`/usr/lib/denial-apps/denial-procs-helper` and `packaging/org.denialwm.tasks.policy`
in `/usr/share/polkit-1/actions/`. For a different immutable install path,
set `DENIAL_PROCS_HELPER` when compiling the client and use that same absolute
path in both `org.freedesktop.policykit.exec.path` annotations. The session
needs a Polkit agent and `pkexec` and `systemctl` on PATH.
