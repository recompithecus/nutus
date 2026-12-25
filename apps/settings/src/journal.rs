//! A line in the system journal, whatever Settings' stderr is: Denial starts
//! Settings with stderr on /dev/null, so steps worth finding later (the
//! keyring's) go to journald's own socket, as `denial-settings`. Never a
//! secret: callers log what happened, not what was typed. Without journald
//! the line is dropped.

use std::os::unix::net::UnixDatagram;

const SOCKET: &str = "/run/systemd/journal/socket";

/// How much a line matters, as syslog numbers it.
#[derive(Clone, Copy, Debug)]
pub enum Priority {
    Warning = 4,
    Info = 6,
}

/// The datagram journald reads: one `KEY=value` a line.
fn entry(priority: Priority, message: &str) -> String {
    let message: String = message
        .chars()
        .map(|c| if c == '\n' { ' ' } else { c })
        .collect();
    format!(
        "PRIORITY={}\nSYSLOG_IDENTIFIER=denial-settings\nMESSAGE={message}\n",
        priority as u8
    )
}

pub fn log(priority: Priority, message: &str) {
    if let Ok(socket) = UnixDatagram::unbound() {
        let _ = socket.send_to(entry(priority, message).as_bytes(), SOCKET);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_per_entry() {
        assert_eq!(
            entry(Priority::Info, "keyring create: start\nmore"),
            "PRIORITY=6\nSYSLOG_IDENTIFIER=denial-settings\nMESSAGE=keyring create: start more\n"
        );
    }
}
