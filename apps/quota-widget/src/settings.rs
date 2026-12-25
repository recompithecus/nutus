//! Opening the Quota page in Denial's Settings. A Settings that runs
//! already turns to the page: its second start hands the page over.

use std::process::{Command, Stdio};

/// Settings' window, for the activation token.
pub const APP_ID: &str = "org.denialwm.Settings";

/// Starts `command` and forgets it. `token` lets its window come forward.
pub fn open(command: &[String], token: Option<String>) {
    let Some((program, arguments)) = command.split_first() else {
        return;
    };
    let mut start = Command::new(program);
    start
        .args(arguments)
        .stdin(Stdio::null())
        .env_remove("XDG_ACTIVATION_TOKEN");
    if let Some(token) = token {
        start.env("XDG_ACTIVATION_TOKEN", token);
    }
    match start.spawn() {
        Ok(mut child) => {
            // Waited for, so it does not stay as a zombie.
            std::thread::spawn(move || child.wait());
        }
        Err(error) => eprintln!("quota widget: {program}: {error}"),
    }
}
