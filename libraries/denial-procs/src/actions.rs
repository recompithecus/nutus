use super::{
    Action, ActionError, Actions, Group, Kind, Outcome, Pid, ProcSource, Signal,
    operation::{Operation, Target},
    windows,
};
use std::{io, process::Command};
const HELPER: &str = match option_env!("DENIAL_PROCS_HELPER") {
    Some(path) => path,
    None => "/usr/lib/denial-apps/denial-procs-helper",
};
fn checked(cmd: &mut Command) -> Result<Outcome, ActionError> {
    let output = cmd.output()?;
    if !output.status.success() {
        let msg = String::from_utf8_lossy(&output.stderr);
        return Err(ActionError::Failed(if msg.trim().is_empty() {
            format!("Action failed: {}", output.status)
        } else {
            msg.trim().into()
        }));
    }
    Ok(Outcome::Done)
}
fn privileged(op: Operation, targets: &[Target]) -> Result<Outcome, ActionError> {
    let (verb, n) = match op {
        Operation::Signal(n) => ("signal", n),
        Operation::Nice(n) => ("nice", n),
    };
    let mut cmd = Command::new("pkexec");
    cmd.args(["--disable-internal-agent", HELPER, verb])
        .arg(n.to_string());
    for t in targets {
        cmd.arg(format!("{}:{}:{}", t.pid, t.start, t.uid));
    }
    checked(&mut cmd)
}
impl Actions for ProcSource {
    fn run(&mut self, a: Action) -> Result<Outcome, ActionError> {
        self.perform(a, false)
    }
}
impl ProcSource {
    /// Retry a confirmed NeedsAuth action on the same snapshot. pkexec asks the
    /// session agent, or systemd asks Polkit itself for a system service.
    pub fn run_authorized(&mut self, a: Action) -> Result<Outcome, ActionError> {
        self.perform(a, true)
    }
    fn group(&self, id: &str) -> Result<&Group, ActionError> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .ok_or(ActionError::Gone)
    }
    fn perform(&self, a: Action, authorize: bool) -> Result<Outcome, ActionError> {
        match a {
            Action::Close(id) => {
                let g = self.group(&id)?;
                let leader = g.pids[0];
                if let Some(w) = self.windows.windows.iter().find(|w| w.pid == Some(leader))
                    && windows::close(&w.id)
                {
                    return Ok(Outcome::Done);
                }
                self.apply(&[leader], Operation::Signal(libc::SIGTERM), authorize)
            }
            Action::ForceClose(id) => self.apply(
                &self.group(&id)?.pids,
                Operation::Signal(libc::SIGKILL),
                authorize,
            ),
            Action::Signal(pid, signal) => {
                let sig = match signal {
                    Signal::Term => libc::SIGTERM,
                    Signal::Kill => libc::SIGKILL,
                    Signal::Stop => libc::SIGSTOP,
                    Signal::Cont => libc::SIGCONT,
                    Signal::Hup => libc::SIGHUP,
                };
                self.apply(&[pid], Operation::Signal(sig), authorize)
            }
            Action::Nice(pid, n) => self.apply(&[pid], Operation::Nice(n), authorize),
            Action::EndGame(id) => {
                let g = self.group(&id)?;
                if g.kind != Kind::Game {
                    return Err(ActionError::Invalid);
                }
                self.stop(g, authorize)
            }
            Action::StopUnit(unit) => {
                let mut matches = self
                    .groups
                    .iter()
                    .filter(|g| g.unit.as_ref() == Some(&unit));
                let group = matches.next().ok_or(ActionError::Gone)?;
                if matches.next().is_some() {
                    return Err(ActionError::Invalid);
                }
                self.stop(group, authorize)
            }
        }
    }
    fn stop(&self, group: &Group, authorize: bool) -> Result<Outcome, ActionError> {
        let unit = group.unit.as_deref().ok_or(ActionError::Invalid)?;
        if !unit.ends_with(".service")
            || unit.contains(['*', '?', '[', ']', '/'])
            || unit.starts_with('-')
        {
            return Err(ActionError::Invalid);
        }
        let info = self.cache.get(&group.pids[0]).ok_or(ActionError::Gone)?;
        // SAFETY: geteuid takes no arguments.
        let user = info
            .cgroup
            .contains(&format!("/user@{}.service/", unsafe { libc::geteuid() }));
        if !user && !authorize {
            return Ok(Outcome::NeedsAuth);
        }
        checked(Command::new("systemctl").args([
            if user { "--user" } else { "--system" },
            "stop",
            "--",
            unit,
        ]))
    }
    fn apply(&self, pids: &[Pid], op: Operation, authorize: bool) -> Result<Outcome, ActionError> {
        op.validate().map_err(|_| ActionError::Invalid)?;
        // SAFETY: geteuid takes no arguments.
        let uid = unsafe { libc::geteuid() };
        let mut targets = Vec::new();
        for &pid in pids {
            if pid <= 1 {
                return Err(ActionError::Invalid);
            }
            let info = self.cache.get(&pid).ok_or(ActionError::Gone)?;
            targets.push(Target {
                pid,
                start: info.start,
                uid: info.uid,
            });
        }
        if authorize {
            return privileged(op, &targets);
        }
        if targets.iter().any(|t| t.uid != uid) {
            return Ok(Outcome::NeedsAuth);
        }
        let mut result = Ok(Outcome::Done);
        for target in targets {
            if let Err(e) = target.apply(op) {
                match e.kind() {
                    io::ErrorKind::PermissionDenied => return Ok(Outcome::NeedsAuth),
                    io::ErrorKind::NotFound => result = Err(ActionError::Gone),
                    _ => result = Err(e.into()),
                }
            }
        }
        result
    }
}
