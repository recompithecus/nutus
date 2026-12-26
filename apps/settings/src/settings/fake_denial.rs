//! A deniald for tests that keeps nothing: Settings' tests talk to it
//! instead of the machine's Denial, if it has one, and never wait out a
//! missing one. It answers Denial's settings document with what a test
//! gives it, takes every change without keeping it, and answers any other
//! request with an empty result.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

use serde_json::{Value, json};

/// Starts the fake on a socket of its own and returns that socket's path.
/// Every connection gets `document` as Denial's settings.
pub(super) fn start(document: fn() -> Value) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("settings-tests-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory for the fake deniald");
    let socket = directory.join("control.sock");
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).expect("the fake deniald's socket");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || serve(stream, document));
        }
    });
    socket
}

/// Answers one request on `stream`; a subscription stays open until
/// Settings lets it go.
fn serve(mut stream: UnixStream, document: fn() -> Value) {
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reading);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let request: Value = serde_json::from_str(&line).unwrap_or_default();
    let method = request["method"].as_str().unwrap_or_default();
    let result = match method {
        "settings.document.get" | "settings.document.subscribe" => {
            json!({"document": document().to_string(), "revision": 1})
        }
        _ => json!({}),
    };
    let _ = writeln!(stream, "{}", json!({"ok": true, "result": result}));
    if method == "settings.document.subscribe" {
        let _ = reader.read_line(&mut String::new());
    }
}
