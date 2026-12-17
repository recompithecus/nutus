use super::{
    Action, ActionError, Actions, Group, Kind, Manager, Outcome, Pid, Proc, ProcSource, Signal,
    Target, UnitTarget, operation::Operation,
};
use std::{io, process::Command};
const HELPER: &str = match option_env!("DENIAL_PROCS_HELPER") {
    Some(p) => p,
    None => "/usr/lib/denial-apps/denial-procs-helper",
};
impl Proc {
    pub fn target(&self) -> Target {
        Target {
            pid: self.pid,
            start_time: self.start_time,
            uid: self.uid,
        }
    }
}
impl Group {
    /// Capture this row's exact action before showing the confirmation.
    pub fn action(&self, force: bool) -> Option<Action> {
        let leader = *self.targets.first()?;
        if let Some(unit) = &self.unit {
            let service = UnitTarget {
                unit: unit.clone(),
                manager: self.manager,
                targets: self.targets.clone(),
            };
            return Some(if self.kind == Kind::Game {
                Action::EndGame(service)
            } else {
                Action::StopUnit(service)
            });
        }
        if !matches!(self.kind, Kind::App | Kind::Android) {
            return None;
        }
        Some(if force {
            Action::ForceClose(self.targets.clone())
        } else {
            Action::Close(leader)
        })
    }
}
impl Action {
    pub fn targets(&self) -> &[Target] {
        match self {
            Self::Close(t) | Self::Signal(t, _) | Self::Nice(t, _) => std::slice::from_ref(t),
            Self::ForceClose(ts) => ts,
            Self::EndGame(s) | Self::StopUnit(s) => &s.targets,
        }
    }
    pub fn needs_auth(&self, uid: u32) -> bool {
        self.targets().iter().any(|t| t.uid != uid)
            || matches!(self,Self::EndGame(s)|Self::StopUnit(s) if s.manager!=Manager::User(uid))
    }
}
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
        cmd.arg(format!("{}:{}:{}", t.pid, t.start_time, t.uid));
    }
    checked(&mut cmd)
}
impl Actions for ProcSource {
    fn run(&mut self, a: Action) -> Result<Outcome, ActionError> {
        self.perform(a, false)
    }
}
impl ProcSource {
    pub fn run_authorized(&mut self, a: Action) -> Result<Outcome, ActionError> {
        self.perform(a, true)
    }
    fn perform(&self, a: Action, authorized: bool) -> Result<Outcome, ActionError> {
        let targets = a.targets();
        if targets.is_empty() || targets.iter().any(|t| t.pid <= 1) {
            return Err(ActionError::Invalid);
        }
        // SAFETY: geteuid has no arguments.
        let uid = unsafe { libc::geteuid() };
        if !authorized && a.needs_auth(uid) {
            return Ok(Outcome::NeedsAuth);
        }
        let skipped: Vec<Pid> = targets
            .iter()
            .filter(|t| t.verify().is_err())
            .map(|t| t.pid)
            .collect();
        if !skipped.is_empty() {
            return Err(ActionError::Skipped(skipped));
        }
        if !matches!(a, Action::Nice(..) | Action::Signal(..))
            && !self
                .groups
                .iter()
                .any(|g| g.action(matches!(a, Action::ForceClose(_))).as_ref() == Some(&a))
        {
            return Err(ActionError::Gone);
        }
        let op = match &a {
            Action::EndGame(s) | Action::StopUnit(s) => return stop(s, uid),
            Action::Close(_) => Operation::Signal(libc::SIGTERM),
            Action::ForceClose(_) => Operation::Signal(libc::SIGKILL),
            Action::Signal(_, signal) => Operation::Signal(match signal {
                Signal::Term => libc::SIGTERM,
                Signal::Kill => libc::SIGKILL,
                Signal::Stop => libc::SIGSTOP,
                Signal::Cont => libc::SIGCONT,
                Signal::Hup => libc::SIGHUP,
            }),
            Action::Nice(_, n) => Operation::Nice(*n),
        };
        op.validate().map_err(|_| ActionError::Invalid)?;
        if authorized {
            return privileged(op, targets);
        }
        for t in targets {
            if let Err(e) = t.apply(op) {
                return match e.kind() {
                    io::ErrorKind::PermissionDenied => Ok(Outcome::NeedsAuth),
                    io::ErrorKind::NotFound => Err(ActionError::Skipped(vec![t.pid])),
                    _ => Err(e.into()),
                };
            }
        }
        Ok(Outcome::Done)
    }
}
fn stop(s: &UnitTarget, uid: u32) -> Result<Outcome, ActionError> {
    if !s.unit.ends_with(".service")
        || s.unit.contains(['*', '?', '[', ']', '/'])
        || s.unit.starts_with('-')
    {
        return Err(ActionError::Invalid);
    }
    let mut cmd = Command::new("systemctl");
    match s.manager {
        Manager::System => cmd.arg("--system"),
        Manager::User(owner) if owner == uid => cmd.arg("--user"),
        Manager::User(owner) => cmd.arg("--user").arg(format!("--machine={owner}@.host")),
    };
    checked(cmd.args(["stop", "--", &s.unit]))
}
