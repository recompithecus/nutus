//! The agent as a process of its own against stand-ins for logind and polkitd
//! on a private bus. They keep the two rules that matter: a user service is in
//! no session, and polkitd takes its user's display session instead. Needs
//! `dbus-daemon` on PATH and says so where there is none.

use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader},
    os::unix::net::UnixListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::AtomicBool,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use zbus::{
    blocking::{Connection, connection::Builder},
    fdo,
    message::Header,
    zvariant::{OwnedObjectPath, OwnedValue},
};

use super::{AgentError, Ended};

const DENIAL: &str = "24";
const SSH: &str = "14";
const USER: &str = "/org/freedesktop/login1/user/me";
const WAIT: Duration = Duration::from_secs(10);

type Display = Arc<Mutex<String>>;

fn session(id: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("/org/freedesktop/login1/session/_{id}")).unwrap()
}

fn uid() -> u32 {
    // SAFETY: getuid has no pointer arguments or side effects.
    unsafe { libc::getuid() }
}

struct Logind;

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Logind {
    /// This process is the compositor; the agent is a user service.
    #[zbus(name = "GetSessionByPID")]
    fn get_session_by_pid(&self, pid: u32) -> fdo::Result<OwnedObjectPath> {
        if pid == std::process::id() {
            Ok(session(DENIAL))
        } else {
            Err(fdo::Error::Failed("No session for this PID".into()))
        }
    }
    fn get_user(&self, user: u32) -> fdo::Result<OwnedObjectPath> {
        assert_eq!(user, uid());
        Ok(OwnedObjectPath::try_from(USER).unwrap())
    }
}

struct Session(&'static str);

#[zbus::interface(name = "org.freedesktop.login1.Session")]
impl Session {
    #[zbus(property)]
    fn id(&self) -> String {
        self.0.into()
    }
    #[zbus(property)]
    fn user(&self) -> (u32, OwnedObjectPath) {
        (uid(), OwnedObjectPath::try_from(USER).unwrap())
    }
    #[zbus(property)]
    fn locked_hint(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn active(&self) -> bool {
        true
    }
}

struct User(Display);

#[zbus::interface(name = "org.freedesktop.login1.User")]
impl User {
    #[zbus(property)]
    fn display(&self) -> (String, OwnedObjectPath) {
        let id = self.0.lock().unwrap().clone();
        let path = session(&id);
        (id, path)
    }
}

/// An accepted registration: the session and the agent's bus name.
type Registration = (String, String);

struct Polkitd {
    display: Display,
    registered: Sender<Registration>,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Polkitd {
    fn register_authentication_agent(
        &self,
        subject: (String, HashMap<String, OwnedValue>),
        _locale: String,
        _path: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), AgentError> {
        assert_eq!(subject.0, "unix-session");
        let id = String::try_from(subject.1["session-id"].clone()).unwrap();
        if id != *self.display.lock().unwrap() {
            return Err(AgentError::Failed(
                "Passed session and the session the caller is in differs. They must be equal for now."
                    .into(),
            ));
        }
        self.registered
            .send((id, header.sender().unwrap().to_string()))
            .unwrap();
        Ok(())
    }
}

struct World {
    display: Display,
    registered: Receiver<Registration>,
    bus: Connection,
    users: PathBuf,
    children: Vec<Child>,
    _servers: [Connection; 2],
    _compositor: UnixListener,
    _folder: tempfile::TempDir,
}

impl Drop for World {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl World {
    /// Denial's session 24 runs beside the SSH login 14, and `display` is the
    /// user's display session when the agent starts. None without dbus-daemon.
    fn start(display: &str) -> Option<Self> {
        let folder = tempfile::tempdir().unwrap();
        // The agent asks the bus to start polkitd, which takes a service file
        // even for a name that has its owner.
        fs::write(
            folder.path().join("polkitd.service"),
            format!(
                "[D-BUS Service]\nName={}\nExec=/bin/false\n",
                super::AUTHORITY
            ),
        )
        .unwrap();
        let config = folder.path().join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><listen>unix:path={}</listen><auth>EXTERNAL</auth>\
                 <servicedir>{}</servicedir><policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
                 <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
                folder.path().join("bus").display(),
                folder.path().display()
            ),
        )
        .unwrap();
        let mut daemon = match Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(daemon) => daemon,
            Err(error) => {
                eprintln!("skipped: cannot run dbus-daemon: {error}");
                return None;
            }
        };
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim();
        let connect = || Builder::address(address).unwrap();

        let display: Display = Arc::new(Mutex::new(display.into()));
        let logind = connect()
            .serve_at("/org/freedesktop/login1", Logind)
            .unwrap()
            .serve_at(session(DENIAL), Session(DENIAL))
            .unwrap()
            .serve_at(session(SSH), Session(SSH))
            .unwrap()
            .serve_at(USER, User(display.clone()))
            .unwrap()
            .name("org.freedesktop.login1")
            .unwrap()
            .build()
            .unwrap();
        let (sender, registered) = channel();
        let polkitd = connect()
            .serve_at(
                "/org/freedesktop/PolicyKit1/Authority",
                Polkitd {
                    display: display.clone(),
                    registered: sender,
                },
            )
            .unwrap()
            .name(super::AUTHORITY)
            .unwrap()
            .build()
            .unwrap();
        let bus = connect().build().unwrap();

        let compositor = folder.path().join("wayland-0");
        let listener = UnixListener::bind(&compositor).unwrap();
        let users = folder.path().join("users");
        fs::create_dir(&users).unwrap();
        let agent = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("agent::bus::live_tests::agent_process")
            .env("DBUS_SYSTEM_BUS_ADDRESS", address)
            .env("WAYLAND_DISPLAY", &compositor)
            .env("POLKIT_TEST_USERS", &users)
            .spawn()
            .unwrap();
        Some(Self {
            display,
            registered,
            bus,
            users,
            children: vec![daemon, agent],
            _servers: [logind, polkitd],
            _compositor: listener,
            _folder: folder,
        })
    }

    /// As logind does: the state changes, then the user's file is replaced.
    /// No signal: logind sends none while a logged out session has programs.
    fn elect(&self, id: &str) {
        *self.display.lock().unwrap() = id.into();
        let draft = self.users.join("draft");
        fs::write(&draft, format!("DISPLAY={id}\n")).unwrap();
        fs::rename(draft, self.users.join(uid().to_string())).unwrap();
    }

    fn next_registration(&self) -> Registration {
        self.registered
            .recv_timeout(WAIT)
            .expect("the agent registers")
    }

    fn is_connected(&self, name: &str) -> bool {
        zbus::blocking::fdo::DBusProxy::new(&self.bus)
            .unwrap()
            .name_has_owner(name.try_into().unwrap())
            .unwrap()
    }
}

/// The agent's side, started by the tests below as a process of its own.
#[test]
#[ignore = "the other tests start it"]
fn agent_process() {
    let Some(users) = std::env::var_os("POLKIT_TEST_USERS") else {
        return;
    };
    let (events, _events) = channel();
    loop {
        let connection = Connection::system().unwrap();
        let locked = Arc::new(AtomicBool::new(true));
        let ended = super::serve(&connection, Path::new(&users), events.clone(), locked);
        connection.close().unwrap();
        match ended {
            Ok(Ended::Moved) => {}
            Ok(Ended::Replaced) => return,
            Err(error) => panic!("{error}"),
        }
    }
}

#[test]
fn an_older_ssh_login_does_not_stop_registration() {
    let Some(world) = World::start(SSH) else {
        return;
    };
    assert_eq!(world.next_registration().0, SSH);
}

#[test]
fn registration_follows_the_display_session() {
    let Some(world) = World::start(SSH) else {
        return;
    };
    let (id, ssh_agent) = world.next_registration();
    assert_eq!(id, SSH);
    world.elect(DENIAL);
    let (id, denial_agent) = world.next_registration();
    assert_eq!(id, DENIAL);
    assert!(
        !world.is_connected(&ssh_agent),
        "the old registration ended"
    );
    // Logind replaces the file for other changes too.
    world.elect(DENIAL);
    assert!(
        world
            .registered
            .recv_timeout(Duration::from_millis(500))
            .is_err()
    );
    assert!(world.is_connected(&denial_agent));
}
