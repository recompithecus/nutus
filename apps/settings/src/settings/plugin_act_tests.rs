//! Presses on a quota plugin's page, against a deniald that gives the page
//! and answers each `settings.plugins.act` with the next answer of a test.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{Entity, TestAppContext, TestBackgroundExecutorExt, VisualTestContext, size};

use super::super::Screen;
use super::*;
use crate::denial::Link;

fn open_test_window(cx: &mut TestAppContext) -> (Entity<Settings>, VisualTestContext) {
    // The followers still do real I/O, which wakes the test scheduler from
    // other threads (zbus connects on `blocking`'s pool).
    cx.executor().allow_parking();
    cx.add_window_view(|window, cx| Settings::new(None, false, None, window, cx))
}

fn frame(cx: &VisualTestContext) {
    cx.run_until_parked_with_frame();
}

const PAGE: &str = "denial_quota.settings";
const REFILL: &str = "denial_quota.claude.work.refill";
const PIN: &str = "denial_quota.claude.work.pin";

/// How the deniald answers one act.
#[derive(Clone)]
enum Reply {
    Result(&'static str, &'static str),
    Error(&'static str),
    /// It closes the connection.
    Close,
}

/// A deniald of a test's own: what it was asked, and what it still answers.
#[derive(Clone)]
struct Denial {
    socket: PathBuf,
    asked: Arc<Mutex<Vec<Value>>>,
    page: Arc<Mutex<&'static str>>,
}

impl Denial {
    fn new(page: &'static str, replies: &[Reply]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "settings-act-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let socket = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let this = Self {
            socket,
            asked: Arc::default(),
            page: Arc::new(Mutex::new(page)),
        };
        let (served, mut replies) = (this.clone(), Vec::from(replies).into_iter());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let request: Value = serde_json::from_str(&line).unwrap_or_default();
                let answer = if request["method"] == "settings.plugins.act" {
                    served.asked.lock().unwrap().push(request["params"].clone());
                    match replies.next().expect("no more acts were expected") {
                        Reply::Result(result, message) => {
                            json!({"ok": true, "result": {"result": result, "message": message}})
                        }
                        Reply::Error(code) => {
                            json!({"ok": false, "error": {"code": code, "message": ""}})
                        }
                        Reply::Close => continue,
                    }
                } else {
                    let page: Value = serde_json::from_str(*served.page.lock().unwrap()).unwrap();
                    json!({"ok": true, "result": page})
                };
                let _ = writeln!(stream, "{answer}");
            }
        });
        this
    }

    fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }
}

impl Drop for Denial {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// Settings on the quota page, its rows read.
fn shown(denial: &Denial, cx: &mut TestAppContext) -> (Entity<Settings>, VisualTestContext) {
    let (view, mut cx) = open_test_window(cx);
    cx.simulate_resize(size(px(486.), px(1075.)));
    view.update_in(&mut cx, |this, window, cx| {
        this.denial.link = Link::at(denial.socket.clone());
        this.open(
            Screen::PluginOptions {
                page: PAGE.into(),
                part: None,
            },
            window,
            cx,
        );
        this.read_plugin_pages_now(cx);
    });
    until(&view, &mut cx, |this| this.plugin_page(PAGE).is_some());
    settle(&mut cx);
    (view, cx)
}

/// Draws until the page's arrival is over, so what is drawn stays put.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..20 {
        frame(cx);
        cx.update(|window, _| window.refresh());
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    frame(cx);
}

/// Runs until `done`: the deniald answers from a thread of its own.
fn until(view: &Entity<Settings>, cx: &mut VisualTestContext, done: impl Fn(&Settings) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if view.read_with(cx, |this, _| done(this)) {
            return;
        }
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn place() -> Place {
    (PAGE.into(), REFILL.into())
}

fn step(this: &Settings) -> Option<Step> {
    let sheet = this.plugin_options.acts.sheets.get(&place())?;
    Some(sheet.step.clone())
}

fn open_sheet(view: &Entity<Settings>, cx: &mut VisualTestContext) {
    view.update(cx, |this, cx| this.start_plugin_action(PAGE, REFILL, cx));
}

fn confirm(view: &Entity<Settings>, cx: &mut VisualTestContext) {
    view.update_in(cx, |this, window, cx| this.submit_dialog(window, cx));
}

const AUTO: &str = include_str!("fixtures/quota-auto.json");

#[test]
fn a_request_id_is_a_lowercase_uuid_of_version_4() {
    let id = request_id().unwrap();
    let parts: Vec<_> = id.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12]);
    assert!(id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f' | '-')));
    assert_eq!(&id[14..15], "4");
    assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
    assert_ne!(id, request_id().unwrap());
}

#[test]
fn only_a_clear_answer_ends_a_request() {
    let said = |result: &str| Outcome::of(Ok(json!({"result": result, "message": "So."})), true);
    assert_eq!(said("done"), Outcome::Done("So.".into()));
    assert_eq!(said("refused"), Outcome::Refused("So.".into()));
    assert_eq!(said("uncertain"), Outcome::Uncertain("So.".into()));
    assert_eq!(said("later"), Outcome::Uncertain("So.".into()));
    for unclear in ["timeout", "unavailable", "deniald closed the connection"] {
        let outcome = Outcome::of(Err(Refusal(unclear.into())), false);
        assert_eq!(outcome, Outcome::Uncertain(String::new()), "{unclear}");
    }
}

#[test]
fn a_press_the_plugin_never_got_is_refused_unless_an_earlier_try_was_unclear() {
    for (code, why) in [
        ("locked", "Unlock the screen first."),
        ("not_found", "This plugin is not running."),
        ("busy", "Denial is busy. Try again later."),
        ("failed", "The plugin didn't get it."),
        ("unknown_method", "Denial can't do this yet."),
    ] {
        let of = |unclear| Outcome::of(Err(Refusal(code.into())), unclear);
        assert_eq!(of(false), Outcome::Refused(why.into()), "{code}");
        assert_eq!(of(true), Outcome::Uncertain(String::new()), "{code}");
    }
}

#[gpui::test]
fn a_retry_the_plugin_never_got_keeps_the_request(cx: &mut TestAppContext) {
    let denial = Denial::new(
        AUTO,
        &[
            Reply::Error("timeout"),
            Reply::Error("busy"),
            Reply::Error("locked"),
            Reply::Result("done", ""),
        ],
    );
    let (view, ref mut cx) = shown(&denial, cx);
    open_sheet(&view, cx);
    for _ in 1..=3 {
        confirm(&view, cx);
        until(&view, cx, |this| {
            matches!(step(this), Some(Step::Uncertain(_)))
        });
    }
    confirm(&view, cx);
    until(&view, cx, |this| step(this) == Some(Step::Done));
    let asked = denial.asked();
    assert_eq!(asked.len(), 4);
    assert!(asked.iter().all(|ask| *ask == asked[0]));
}

#[gpui::test]
fn a_refill_asks_first_and_closes_when_it_is_done(cx: &mut TestAppContext) {
    let denial = Denial::new(AUTO, &[Reply::Result("done", "Refilled")]);
    let (view, ref mut cx) = shown(&denial, cx);
    open_sheet(&view, cx);
    cx.run_until_parked();
    assert!(denial.asked().is_empty(), "it was sent before it was asked");
    let id = view.read_with(cx, |this, _| {
        this.plugin_options.acts.sheets[&place()]
            .ask
            .request
            .clone()
    });
    confirm(&view, cx);
    // A second tap while it is on its way sends nothing.
    confirm(&view, cx);
    until(&view, cx, |this| step(this) == Some(Step::Done));
    assert_eq!(
        denial.asked(),
        [json!({"page": PAGE, "row": REFILL, "action": "refill", "requestId": id})]
    );
    view.read_with(cx, |this, _| assert!(!this.dialog.is_open()));
}

#[gpui::test]
fn trying_again_sends_the_same_request(cx: &mut TestAppContext) {
    let denial = Denial::new(
        AUTO,
        &[
            Reply::Error("timeout"),
            Reply::Close,
            Reply::Result("uncertain", ""),
            Reply::Result("done", ""),
        ],
    );
    let (view, ref mut cx) = shown(&denial, cx);
    open_sheet(&view, cx);
    for sent in 1..=3 {
        confirm(&view, cx);
        until(&view, cx, |this| {
            matches!(step(this), Some(Step::Uncertain(_)))
        });
        assert_eq!(denial.asked().len(), sent);
        view.read_with(cx, |this, _| assert!(this.dialog.is_open()));
        let said = view.read_with(cx, |this, _| {
            this.plugin_options.acts.sheets[&place()].said().0
        });
        assert_eq!(
            said,
            "No clear answer. Trying again won't use a second refill."
        );
    }
    // Closed and opened again, it goes on with that request.
    view.update_in(cx, |this, window, cx| this.dismiss(window, cx));
    open_sheet(&view, cx);
    confirm(&view, cx);
    until(&view, cx, |this| step(this) == Some(Step::Done));
    let asked = denial.asked();
    assert_eq!(asked.len(), 4);
    assert!(asked.iter().all(|ask| *ask == asked[0]));
}

#[gpui::test]
fn a_refusal_says_why_and_the_next_question_is_a_new_request(cx: &mut TestAppContext) {
    let denial = Denial::new(
        AUTO,
        &[
            Reply::Result("refused", "Not yet."),
            Reply::Result("done", ""),
        ],
    );
    let (view, ref mut cx) = shown(&denial, cx);
    open_sheet(&view, cx);
    confirm(&view, cx);
    until(&view, cx, |this| {
        step(this) == Some(Step::Refused("Not yet.".into()))
    });
    view.read_with(cx, |this, _| assert!(this.dialog.is_open()));
    // The button is held.
    confirm(&view, cx);
    assert_eq!(denial.asked().len(), 1);
    view.update_in(cx, |this, window, cx| this.dismiss(window, cx));
    open_sheet(&view, cx);
    confirm(&view, cx);
    until(&view, cx, |this| step(this) == Some(Step::Done));
    let asked = denial.asked();
    assert_ne!(asked[0]["requestId"], asked[1]["requestId"]);
}

#[gpui::test]
fn a_held_refill_is_not_sent(cx: &mut TestAppContext) {
    let denial = Denial::new(include_str!("fixtures/quota-held.json"), &[]);
    let (view, ref mut cx) = shown(&denial, cx);
    let row = "denial_quota.codex.team.refill";
    view.update(cx, |this, cx| this.start_plugin_action(PAGE, row, cx));
    confirm(&view, cx);
    cx.run_until_parked();
    assert!(denial.asked().is_empty());
}

#[gpui::test]
fn an_open_question_follows_the_page(cx: &mut TestAppContext) {
    let denial = Denial::new(AUTO, &[]);
    let (view, ref mut cx) = shown(&denial, cx);
    open_sheet(&view, cx);
    *denial.page.lock().unwrap() = include_str!("fixtures/quota-offline.json");
    view.update(cx, |this, cx| this.read_plugin_pages_now(cx));
    until(&view, cx, |this| {
        !this.plugin_options.acts.sheets[&place()].offered
    });
    confirm(&view, cx);
    cx.run_until_parked();
    assert!(denial.asked().is_empty());
}

#[gpui::test]
fn each_press_of_a_pin_is_a_request_of_its_own(cx: &mut TestAppContext) {
    let denial = Denial::new(AUTO, &[Reply::Close, Reply::Result("done", "")]);
    let (view, ref mut cx) = shown(&denial, cx);
    settle(cx);
    let pin: &'static str = format!("plugin-act:{PIN}:pin").leak();
    for sent in 1..=2 {
        let at = cx.debug_bounds(pin).expect("Pin is drawn").center();
        cx.simulate_click(at, gpui::Modifiers::none());
        until(&view, cx, |this| {
            this.plugin_options.acts.sending.is_empty()
        });
        assert_eq!(denial.asked().len(), sent);
        settle(cx);
    }
    let asked = denial.asked();
    assert_eq!(asked[0]["action"], "pin");
    assert_ne!(asked[0]["requestId"], asked[1]["requestId"]);
}

#[gpui::test]
fn what_cannot_be_pressed_offline_sends_nothing(cx: &mut TestAppContext) {
    let denial = Denial::new(include_str!("fixtures/quota-offline.json"), &[]);
    let (view, ref mut cx) = shown(&denial, cx);
    settle(cx);
    let pin: &'static str = format!("plugin-act:{PIN}:pin").leak();
    let at = cx.debug_bounds(pin).expect("Pin is drawn").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    open_sheet(&view, cx);
    cx.run_until_parked();
    assert!(denial.asked().is_empty());
    view.read_with(cx, |this, _| assert!(!this.dialog.is_open()));
}

const SWITCHES: &str = r#"{"pages": [{"id": "denial_quota.settings", "title": "Builds", "rows": [
    {"id": "charger", "label": "Only on the charger", "description": "", "initial": null, "kind": "action",
        "button": {"id": "off", "label": "Turn off", "enabled": true}, "note": "On", "noteTone": "none", "on": true},
    {"id": "cores", "label": "Cores", "description": "", "initial": null, "kind": "action",
        "button": {"id": "2", "label": "Change", "enabled": true}, "note": "1", "noteTone": "none",
        "choices": [{"value": "1", "label": "1"}, {"value": "2", "label": "2"}], "picked": "1"},
    {"id": "gone", "label": "Held", "description": "", "initial": null, "kind": "action",
        "button": {"id": "2", "label": "Change", "enabled": false}, "note": "1", "noteTone": "none",
        "choices": [{"value": "1", "label": "1"}, {"value": "2", "label": "2"}], "picked": "1"}]}]}"#;

#[gpui::test]
fn a_switch_and_a_choice_ask_the_plugin_and_keep_nothing(cx: &mut TestAppContext) {
    let denial = Denial::new(
        SWITCHES,
        &[
            Reply::Result("refused", "Not now."),
            Reply::Result("done", ""),
        ],
    );
    let (view, ref mut cx) = shown(&denial, cx);
    let kept = view.read_with(cx, |this, _| this.denial.document.clone());
    let at = cx
        .debug_bounds("row-plugin-act:charger")
        .expect("the switch is drawn");
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    until(&view, cx, |this| {
        this.plugin_options.acts.sending.is_empty() && denial.asked().len() == 1
    });
    view.update(cx, |this, cx| this.start_plugin_action(PAGE, "gone", cx));
    view.read_with(cx, |this, _| assert!(!this.dialog.is_open()));
    let pick = |view: &Entity<Settings>, cx: &mut VisualTestContext, ix| {
        view.update_in(cx, |this, window, cx| {
            this.start_plugin_action(PAGE, "cores", cx);
            let Some(Dialog::Pick { pick, picked, .. }) = this.dialog.active().cloned() else {
                panic!("no choices");
            };
            assert_eq!(picked, 0);
            this.close_dialog();
            pick(this, ix, window, cx);
        });
    };
    // The one in use is no change.
    pick(&view, cx, 0);
    pick(&view, cx, 1);
    until(&view, cx, |this| {
        this.plugin_options.acts.sending.is_empty() && denial.asked().len() == 2
    });
    let asked = denial.asked();
    assert_eq!(
        (&asked[0]["row"], &asked[0]["action"]),
        (&json!("charger"), &json!("off"))
    );
    assert_eq!(
        (&asked[1]["row"], &asked[1]["action"]),
        (&json!("cores"), &json!("2"))
    );
    view.read_with(cx, |this, _| assert!(this.denial.document == kept));
}
