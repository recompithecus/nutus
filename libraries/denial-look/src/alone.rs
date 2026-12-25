//! For tests of what an app draws: a run of some of them in a process of its
//! own, whose home has nothing in it. The theme, the input and the
//! environment are a process's own, and the machine's settings and themes
//! would change what is drawn.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::Input;

/// The home of a process [`run_alone`] started.
const HOME: &str = "DENIAL_TEST_HOME";

/// The home of this process where [`run_alone`] started it. A test it runs
/// does nothing without one.
#[doc(hidden)]
pub fn alone() -> Option<PathBuf> {
    std::env::var_os(HOME).map(PathBuf::from)
}

/// Runs the `count` tests whose names have `tests` in them, once for each
/// input and at the same time, and fails with what a failed run said.
///
/// Each has a home with an empty `config/denial` and `data/denial/themes`,
/// and D-Bus buses that are not there.
#[doc(hidden)]
pub fn run_alone(tests: &str, count: usize, inputs: &[Input]) {
    let runs: Vec<_> = inputs.iter().map(|&input| (input, Run::start(tests, input))).collect();
    // All of them end before one may fail, so none is left behind.
    let ended: Vec<_> = runs.into_iter().map(|(input, run)| (input, run.end())).collect();
    for (input, (passed, said)) in ended {
        let all = said.contains(&format!("{count} passed"));
        assert!(passed && all, "{tests}, {input:?}: {said}");
    }
}

struct Run {
    process: Child,
    home: PathBuf,
}

impl Run {
    fn start(tests: &str, input: Input) -> Self {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let name = format!("denial-test-{}-{run}", std::process::id());
        let home = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&home);
        for folder in ["config/denial", "data/denial/themes", "state", "run", "none"] {
            std::fs::create_dir_all(home.join(folder)).expect("a home for the test");
        }
        let nowhere = format!("unix:path={}", home.join("none/bus").display());
        let process = Command::new(std::env::current_exe().expect("this test's program"))
            .args([tests, "--test-threads=1"])
            .env(HOME, &home)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_DATA_DIRS", home.join("none"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_RUNTIME_DIR", home.join("run"))
            .env("DBUS_SESSION_BUS_ADDRESS", &nowhere)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &nowhere)
            .env(
                "DENIAL_SHELL_PROFILE",
                match input {
                    Input::Touch => "mobile",
                    Input::Pointer => "desktop",
                },
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the test's process");
        Self { process, home }
    }

    /// Whether it passed, and what it said.
    fn end(self) -> (bool, String) {
        let ended = self.process.wait_with_output().expect("the test's end");
        let _ = std::fs::remove_dir_all(&self.home);
        let said = [ended.stdout, ended.stderr].concat();
        let said = String::from_utf8_lossy(&said).into_owned();
        (ended.status.success(), said)
    }
}
