//! Shared by the caller and the pkexec helper. Never accept process groups,
//! arbitrary signal numbers, or a PID without its sampled identity.
use std::{
    fs, io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub pid: u32,
    pub start_time: u64,
    pub uid: u32,
}
#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Signal(i32),
    Nice(i32),
}
impl Operation {
    pub fn validate(self) -> io::Result<()> {
        match self {
            Self::Signal(
                libc::SIGTERM | libc::SIGKILL | libc::SIGSTOP | libc::SIGCONT | libc::SIGHUP,
            )
            | Self::Nice(-20..=19) => Ok(()),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }
}
impl Target {
    pub(crate) fn verify(self) -> io::Result<OwnedFd> {
        if !(2..=i32::MAX as u32).contains(&self.pid) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // SAFETY: pidfd_open accepts a positive PID and zero flags.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, self.pid, 0) } as i32;
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: pidfd_open returned a new descriptor owned by this call.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let stat = fs::read(format!("/proc/{}/stat", self.pid))?;
        let start = String::from_utf8_lossy(&stat)
            .rsplit_once(") ")
            .and_then(|(_, fields)| fields.split_ascii_whitespace().nth(19)?.parse::<u64>().ok());
        let status = fs::read_to_string(format!("/proc/{}/status", self.pid))?;
        let uid = status
            .lines()
            .find_map(|s| s.strip_prefix("Uid:"))
            .and_then(|s| s.split_ascii_whitespace().nth(1)?.parse::<u32>().ok());
        if start != Some(self.start_time) || uid != Some(self.uid) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Process changed"));
        }
        Ok(fd)
    }
    pub(crate) fn apply(self, op: Operation) -> io::Result<()> {
        op.validate()?;
        let fd = self.verify()?;
        // SAFETY: only positive validated PIDs and bounded values; null siginfo
        // asks the kernel to supply the sender. Linux has no pidfd setpriority.
        let result = unsafe {
            match op {
                Operation::Nice(n) => libc::setpriority(libc::PRIO_PROCESS, self.pid, n),
                Operation::Signal(sig) => libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    fd.as_raw_fd(),
                    sig,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                ) as i32,
            }
        };
        let failure = (result != 0).then(io::Error::last_os_error);
        // Recheck immediately. PID reuse inside setpriority itself cannot be
        // undone, but the post-check prevents reporting it as success.
        if matches!(op, Operation::Nice(_)) {
            self.verify()?;
        }
        if let Some(e) = failure {
            Err(e)
        } else {
            Ok(())
        }
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.pid.fmt(f)
    }
}
