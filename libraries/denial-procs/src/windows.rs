use super::{Pid, floor::Floor};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::PathBuf,
    time::Duration,
};
#[derive(Default, Deserialize)]
pub(crate) struct Windows {
    pub windows: Vec<Window>,
    #[serde(default)]
    pub idle_inhibitors: Vec<Inhibitor>,
    #[serde(default)]
    pub sleep_holds: Vec<SleepHold>,
    pub game: Option<Game>,
}
#[derive(Deserialize)]
pub(crate) struct Window {
    pub id: Value,
    pub pid: Option<Pid>,
    pub app_id: Option<String>,
    pub title: Option<String>,
    #[serde(default)]
    pub paused: bool,
}
impl Window {
    /// Denial's id as text: `"19"` and `19` are the same window.
    pub fn key(&self) -> String {
        match &self.id {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }
}
#[derive(Deserialize)]
pub(crate) struct Inhibitor {
    pub pid: Option<Pid>,
    pub window: Option<Value>,
    pub why: String,
    /// A Wayland inhibitor holds only while its window is shown.
    #[serde(default = "holds")]
    pub active: bool,
}
fn holds() -> bool {
    true
}
/// What keeps the system awake while the screen still goes dark: `sound`
/// or `recording` for a stream, `dbus` for the inhibit portal.
#[derive(Deserialize)]
pub(crate) struct SleepHold {
    pub pid: Option<Pid>,
    pub why: String,
}
#[derive(Deserialize)]
pub(crate) struct Game {
    pub pid: Option<Pid>,
    pub window: Option<Value>,
    pub floors: Vec<Floor>,
}
fn request() -> Option<Value> {
    let path = env::var_os("DENIAL_SOCKET")
        .map(PathBuf::from)
        .or_else(|| {
            Some(PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?).join("denial/control.sock"))
        })?;
    let m = fs::symlink_metadata(&path).ok()?;
    // SAFETY: geteuid takes no arguments.
    if !path.is_absolute()
        || !m.file_type().is_socket()
        || m.mode() & 0o077 != 0
        || m.uid() != unsafe { libc::geteuid() }
    {
        return None;
    }
    exchange(UnixStream::connect(path).ok()?)
}
fn exchange(mut stream: UnixStream) -> Option<Value> {
    let timeout = Some(Duration::from_millis(850));
    stream.set_read_timeout(timeout).ok()?;
    stream.set_write_timeout(timeout).ok()?;
    writeln!(
        stream,
        "{}",
        json!({"version":1,"id":1,"method":"windows.get","params":{}})
    )
    .ok()?;
    let mut line = String::new();
    BufReader::new(stream.take(1024 * 1024))
        .read_line(&mut line)
        .ok()?;
    let mut response: Value = serde_json::from_str(&line).ok()?;
    if response["version"] != 1 || response["id"] != 1 || response["ok"] != true {
        return None;
    }
    Some(response.get_mut("result")?.take())
}
pub(crate) fn read() -> Option<Windows> {
    serde_json::from_value(request()?).ok()
}
#[test]
fn control_round_trip() {
    let (client, mut server) = UnixStream::pair().unwrap();
    let peer = std::thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(&server).read_line(&mut line).unwrap();
        let envelope: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(
            envelope,
            json!({"version":1,"id":1,"method":"windows.get","params":{}})
        );
        // Allow the full portal timeout and scheduler response.
        std::thread::sleep(Duration::from_millis(350));
        let result = json!({"windows":[{"id":"8","pid":902991}],"game":{"window":"8","pid":902991,"floors":[{"tid":902991,"util_min":615}]}});
        writeln!(
            server,
            "{}",
            json!({"version":1,"id":1,"ok":true,"result":result})
        )
        .unwrap();
    });
    let reply: Windows = serde_json::from_value(exchange(client).unwrap()).unwrap();
    peer.join().unwrap();
    assert_eq!(
        reply.game.unwrap().floors,
        [Floor {
            tid: 902991,
            util_min: 615
        }]
    );
}
