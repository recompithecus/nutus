//! Settings on real theme files and over a stand-in for deniald's settings
//! document, so a test checks what Settings writes and draws.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gpui::{
    Entity, KeyDownEvent, Modifiers, TestAppContext, TestBackgroundExecutorExt, VisualTestContext,
    px, size,
};
use serde_json::{Value, json};

use super::themes::READ;
use super::{Screen, Settings, dialog_tests::no_buses, test_window};
use crate::denial;

/// The settings document as deniald keeps it.
#[derive(Default)]
pub(super) struct Kept {
    pub(super) document: Value,
    pub(super) revision: u64,
    /// Another change gets there first, this many times.
    pub(super) conflicts: usize,
    /// Every revision an apply named, and what it asked to keep.
    pub(super) applied: Vec<(u64, Value)>,
    pub(super) followers: Vec<UnixStream>,
}

impl Kept {
    fn snapshot(&self) -> Value {
        json!({"revision": self.revision, "document": self.document.to_string()})
    }

    fn keep(&mut self, document: Value) {
        self.document = document;
        self.revision += 1;
        let snapshot = self.snapshot();
        self.followers
            .retain_mut(|to| say(to, &json!({"ok": true, "result": snapshot})));
    }
}

pub(super) fn say(to: &mut UnixStream, answer: &Value) -> bool {
    writeln!(to, "{answer}").is_ok()
}

pub(super) fn lock(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Answers the three calls Settings makes about its document, as
/// docs/protocol/control-v1.md has them.
pub(super) fn serve(socket: &Path, document: Value) -> Arc<Mutex<Kept>> {
    let kept = Arc::new(Mutex::new(Kept {
        document,
        revision: 7,
        ..Kept::default()
    }));
    let listener = UnixListener::bind(socket).expect("the socket");
    let served = kept.clone();
    std::thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            // Each on its own: one that never asks must not hold up the rest.
            let kept = served.clone();
            std::thread::spawn(move || {
                let mut line = String::new();
                let mut from = BufReader::new(connection.try_clone().expect("a second handle"));
                if from.read_line(&mut line).unwrap_or(0) > 0 {
                    let asked = serde_json::from_str(&line).expect("JSON");
                    answer(&kept, connection, &asked);
                }
            });
        }
    });
    kept
}

fn answer(kept: &Mutex<Kept>, mut to: UnixStream, asked: &Value) {
    let mut kept = lock(kept);
    match asked["method"].as_str() {
        Some("settings.document.get") => {
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
        }
        Some("settings.document.subscribe") => {
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
            kept.followers.push(to);
        }
        Some("settings.document.apply") => {
            if kept.conflicts > 0 {
                kept.conflicts -= 1;
                kept.revision += 1;
            }
            let expected = asked["params"]["expected_revision"].as_u64().unwrap();
            let document = asked["params"]["document"].as_str().unwrap();
            let document: Value = serde_json::from_str(document).unwrap();
            kept.applied.push((expected, document.clone()));
            if expected != kept.revision {
                say(
                    &mut to,
                    &json!({"ok": false, "error": {"code": "conflict"}}),
                );
                return;
            }
            kept.keep(document);
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
        }
        _ => {
            say(
                &mut to,
                &json!({"ok": false, "error": {"code": "unknown_method"}}),
            );
        }
    }
}

/// One test's Settings on the Theme page of a desk window, its deniald, and
/// the one theme folder there is. One at a time: the folder is named by the
/// environment, which every test here shares.
pub(super) struct Page {
    pub(super) view: Entity<Settings>,
    pub(super) cx: VisualTestContext,
    pub(super) kept: Arc<Mutex<Kept>>,
    pub(super) root: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub(super) fn theme(name: &str) -> String {
    json!({"format": 1, "id": name, "name": titled(name), "apps": {}}).to_string()
}

fn titled(id: &str) -> String {
    id[..1].to_uppercase() + &id[1..]
}

pub(super) fn page(themes: &[&str], appearance: Value, cx: &mut TestAppContext) -> Page {
    static ALONE: Mutex<()> = Mutex::new(());
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    no_buses();
    // A folder and a socket no test before used: its Settings may still have
    // something to say to its own.
    static TESTS: AtomicUsize = AtomicUsize::new(0);
    let test = TESTS.fetch_add(1, Ordering::Relaxed);
    let name = format!("settings-themes-{}-{test}", std::process::id());
    let root = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("denial/themes")).unwrap();
    // SAFETY: only these tests read or set these, one at a time, and through
    // std::env, whose lock orders them with other readers.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", &root);
        std::env::set_var("XDG_DATA_DIRS", root.join("none"));
    }
    let kept = serve(
        &root.join("control.sock"),
        json!({"appearance": appearance, "power": {"idleDpmsEnabled": true}}),
    );
    let (view, mut cx) = test_window::open(cx);
    cx.simulate_resize(size(px(1000.), px(720.)));
    let link = denial::Link::at(root.join("control.sock"));
    view.update(&mut cx, |this, cx| {
        this.denial.link = link;
        this.denial.document = None;
        this._display = cx.spawn(async move |this, cx| Settings::follow_display(this, cx).await);
    });
    let mut page = Page {
        view,
        cx,
        kept,
        root,
        _alone: alone,
    };
    for id in themes {
        page.put(id, &theme(id));
    }
    page.view.update_in(&mut page.cx, |this, window, cx| {
        this.open(Screen::Themes, window, cx)
    });
    page.until("the page", |this| {
        this.denial.document.is_some() && !this.themes.rows.is_empty()
    });
    page.settle();
    page
}

impl Page {
    pub(super) fn file(&self, id: &str) -> PathBuf {
        self.root.join(format!("denial/themes/{id}.json"))
    }

    pub(super) fn put(&self, id: &str, content: &str) {
        std::fs::write(self.file(id), content).unwrap();
    }

    /// Runs Settings until `done`: its deniald answers from another thread.
    pub(super) fn until(&mut self, what: &str, done: impl Fn(&Settings) -> bool) {
        // By the clock: a busy host may take seconds for an answer.
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(20) {
            test_window::frame(&self.cx);
            if self.view.read_with(&self.cx, |this, _| done(this)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (document, rows) = self.view.read_with(&self.cx, |this, _| {
            (this.denial.document.is_some(), this.themes.rows.len())
        });
        panic!("waited in vain for {what}; document {document}, {rows} rows");
    }

    /// Past what moves as a page opens.
    pub(super) fn settle(&mut self) {
        std::thread::sleep(Duration::from_millis(700));
        self.view.update(&mut self.cx, |_, cx| cx.notify());
        test_window::frame(&self.cx);
    }

    /// Lets the folders be read again.
    pub(super) fn read_again(&mut self) {
        self.cx.executor().advance_clock(READ * 2);
        test_window::frame(&self.cx);
    }

    /// The rows: each id, and whether it can be picked.
    pub(super) fn rows(&self) -> Vec<(String, bool)> {
        self.view.read_with(&self.cx, |this, _| {
            let rows = this.themes.rows.iter();
            rows.map(|row| (row.id.clone(), row.usable)).collect()
        })
    }

    pub(super) fn in_use(&self) -> String {
        self.view
            .read_with(&self.cx, |this, _| this.theme_in_use().unwrap().to_owned())
    }

    pub(super) fn click(&mut self, selector: &'static str) {
        let row = self.cx.debug_bounds(selector).expect("the row is drawn");
        self.cx.simulate_click(row.center(), Modifiers::none());
        test_window::frame(&self.cx);
    }

    pub(super) fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        test_window::frame(&self.cx);
    }

    /// Enter or Space, down and up: a pick comes with the key's release.
    pub(super) fn press(&mut self, key: &'static str) {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
        test_window::frame(&self.cx);
    }

    pub(super) fn on(&self) -> Option<String> {
        let mut cx = self.cx.clone();
        self.view
            .update_in(&mut cx, |this, window, _| this.keyboard_on(window))
    }

    pub(super) fn applied(&self) -> Vec<(u64, Value)> {
        lock(&self.kept).applied.clone()
    }

    pub(super) fn until_applied(&mut self, count: usize) {
        let kept = self.kept.clone();
        self.until("the write", |_| lock(&kept).applied.len() >= count);
        test_window::frame(&self.cx);
    }
}
