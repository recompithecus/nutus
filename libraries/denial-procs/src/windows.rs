use super::{Floor, Pid};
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
#[derive(Deserialize)]
pub(crate) struct Inhibitor {
    pub pid: Option<Pid>,
    pub window: Option<Value>,
    pub why: String,
}
#[derive(Deserialize)]
pub(crate) struct Game {
    pub pid: Option<Pid>,
    pub window: Option<Value>,
    pub floors: Vec<Floor>,
}
fn request(method: &str, params: Value) -> Option<Value> {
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
    exchange(UnixStream::connect(path).ok()?, method, params)
}
fn exchange(mut stream: UnixStream, method: &str, params: Value) -> Option<Value> {
    let timeout = Some(Duration::from_millis(200));
    stream.set_read_timeout(timeout).ok()?;
    stream.set_write_timeout(timeout).ok()?;
    writeln!(
        stream,
        "{}",
        json!({"version":1,"id":1,"method":method,"params":params})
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
    serde_json::from_value(request("windows.get", json!({}))?).ok()
}
pub(crate) fn close(id: &Value) -> bool {
    request("close", json!({"id":id})).is_some()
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
        let result = json!({"windows":[{"id":"8","pid":902991}],"game":{"window":"8","pid":902991,"floors":[{"tid":902991,"util_min":615}]}});
        writeln!(
            server,
            "{}",
            json!({"version":1,"id":1,"ok":true,"result":result})
        )
        .unwrap();
    });
    let reply: Windows =
        serde_json::from_value(exchange(client, "windows.get", json!({})).unwrap()).unwrap();
    peer.join().unwrap();
    assert_eq!(
        reply.game.unwrap().floors,
        [Floor::Utilization {
            tid: 902991,
            util_min: 615
        }]
    );
}
