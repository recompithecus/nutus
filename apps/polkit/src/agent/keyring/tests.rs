//! The prompter's protocol against a recording of what it does, with a
//! caller's half of the secret exchange.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use denial_keyring::exchange::Exchange;
use serde_json::Value;
use zbus::zvariant::{OwnedValue, Value as Variant};
use zeroize::Zeroizing;

use super::{Caller, Card, Command, Effects, Prompter, ui};

#[derive(Default)]
struct Log {
    ready: Vec<(Caller, String, String)>,
    done: Vec<Caller>,
    shown: Vec<u64>,
    sent: Vec<Value>,
    checks: Vec<(u64, String)>,
}

#[derive(Clone, Default)]
struct Record(Rc<RefCell<Log>>);

struct Shown(Rc<RefCell<Log>>);

impl Card for Shown {
    fn send(&self, message: Value) {
        self.0.borrow_mut().sent.push(message);
    }
}

impl Effects for Record {
    fn ready(
        &mut self,
        caller: &Caller,
        reply: &str,
        _: HashMap<String, OwnedValue>,
        exchange: String,
    ) {
        self.0
            .borrow_mut()
            .ready
            .push((caller.clone(), reply.to_owned(), exchange));
    }
    fn done(&mut self, caller: &Caller) {
        self.0.borrow_mut().done.push(caller.clone());
    }
    fn show(&mut self, id: u64) -> Result<Box<dyn Card>, String> {
        self.0.borrow_mut().shown.push(id);
        Ok(Box::new(Shown(self.0.clone())))
    }
    fn check(&mut self, id: u64, password: Zeroizing<String>) {
        self.0.borrow_mut().checks.push((id, password.to_string()));
    }
}

fn caller(name: &str) -> Caller {
    Caller {
        name: name.to_owned(),
        path: "/org/gnome/keyring/Prompt/p1".to_owned(),
    }
}

fn marker() -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "polkit-keyring-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    denial_keyring::declined::path_in(&folder)
}

struct Daemon {
    exchange: Exchange,
    caller: Caller,
}

impl Daemon {
    /// Begins prompting and reads the prompter's first half.
    fn begin(prompter: &mut Prompter<Record>, log: &Record, name: &str) -> Self {
        let caller = caller(name);
        prompter.command(Command::Begin(caller.clone())).unwrap();
        let mut exchange = Exchange::new().unwrap();
        let first = log.0.borrow().ready.last().unwrap().2.clone();
        exchange.receive(&first).unwrap();
        Self { exchange, caller }
    }

    fn perform(
        &self,
        prompter: &mut Prompter<Record>,
        kind: &str,
        props: &[(&str, Variant<'static>)],
    ) -> Result<(), String> {
        let changed = props
            .iter()
            .map(|(k, v)| ((*k).to_owned(), OwnedValue::try_from(v.clone()).unwrap()))
            .collect();
        prompter.command(Command::Perform {
            caller: self.caller.clone(),
            kind: kind.to_owned(),
            changed,
            exchange: self.exchange.send(None).unwrap(),
        })
    }

    /// The last answer: its reply and the password it carried.
    fn answer(&mut self, log: &Record) -> (String, Option<String>) {
        let (_, reply, exchange) = log.0.borrow().ready.last().unwrap().clone();
        let secret = self.exchange.receive(&exchange).unwrap();
        (
            reply,
            secret.map(|s| String::from_utf8(s.to_vec()).unwrap()),
        )
    }
}

/// The prompt of the last request the card had.
fn prompt_of(log: &Record) -> u64 {
    let log = log.0.borrow();
    log.sent
        .iter()
        .rev()
        .find_map(|m| m["prompt"].as_u64())
        .unwrap()
}

fn type_password(prompter: &mut Prompter<Record>, log: &Record, text: &str) {
    let card = log.0.borrow().shown[0];
    let prompt = prompt_of(log);
    prompter
        .command(Command::Ui(
            card,
            ui::Input::Response {
                prompt,
                text: text.into(),
            },
        ))
        .unwrap();
}

#[test]
fn an_unlock_returns_the_password_sealed() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    assert_eq!(log.0.borrow().ready[0].1, "");
    daemon.perform(&mut prompter, "password", &[]).unwrap();
    let request = log.0.borrow().sent[0].clone();
    assert_eq!(request["kind"], "unlock");
    // No hint arrived: the card names no app.
    assert!(request["app"].is_null());
    type_password(&mut prompter, &log, "hunter2");
    let (reply, secret) = daemon.answer(&log);
    assert_eq!(
        (reply.as_str(), secret.as_deref()),
        ("yes", Some("hunter2"))
    );
    assert!(!log.0.borrow().ready.last().unwrap().2.contains("hunter2"));
    prompter
        .command(Command::Stop(daemon.caller.clone()))
        .unwrap();
    assert_eq!(log.0.borrow().done.len(), 1);
}

#[test]
fn cancel_holds_later_unlocks_back_without_a_card() {
    let log = Record::default();
    let marker = marker();
    let mut prompter = Prompter::new(log.clone(), Some(marker.clone()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon.perform(&mut prompter, "password", &[]).unwrap();
    let card = log.0.borrow().shown[0];
    prompter
        .command(Command::Ui(card, ui::Input::Cancel))
        .unwrap();
    assert_eq!(daemon.answer(&log), ("no".into(), None));
    assert!(denial_keyring::declined::is_set_at(&marker));
    prompter
        .command(Command::Stop(daemon.caller.clone()))
        .unwrap();

    let mut again = Daemon::begin(&mut prompter, &log, ":1.6");
    again.perform(&mut prompter, "password", &[]).unwrap();
    assert_eq!(again.answer(&log), ("no".into(), None));
    assert_eq!(log.0.borrow().shown.len(), 1, "no second card");

    // A screen unlock clears the marker; the next unlock shows a card.
    denial_keyring::declined::clear_at(&marker).unwrap();
    prompter
        .command(Command::Stop(again.caller.clone()))
        .unwrap();
    let third = Daemon::begin(&mut prompter, &log, ":1.7");
    third.perform(&mut prompter, "password", &[]).unwrap();
    assert_eq!(log.0.borrow().shown.len(), 2);
}

#[test]
fn three_wrong_passwords_count_as_cancel() {
    let log = Record::default();
    let marker = marker();
    let mut prompter = Prompter::new(log.clone(), Some(marker.clone()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon.perform(&mut prompter, "password", &[]).unwrap();
    let wrong = || {
        [(
            "warning",
            Variant::from("The unlock password was incorrect"),
        )]
    };
    for left in [2, 1] {
        type_password(&mut prompter, &log, "nope");
        assert_eq!(daemon.answer(&log).0, "yes");
        daemon.perform(&mut prompter, "password", &wrong()).unwrap();
        let request = log.0.borrow().sent.last().unwrap().clone();
        assert_eq!(
            (request["wrong"].as_bool(), request["triesLeft"].as_u64()),
            (Some(true), Some(left))
        );
    }
    type_password(&mut prompter, &log, "nope");
    daemon.answer(&log);
    daemon.perform(&mut prompter, "password", &wrong()).unwrap();
    assert_eq!(daemon.answer(&log), ("no".into(), None));
    assert_eq!(log.0.borrow().sent.last().unwrap()["type"], "failed");
    assert!(denial_keyring::declined::is_set_at(&marker));
}

#[test]
fn a_new_keyring_takes_the_account_password_only_after_pam() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon
        .perform(
            &mut prompter,
            "password",
            &[("password-new", Variant::from(true))],
        )
        .unwrap();
    assert_eq!(log.0.borrow().sent[0]["kind"], "create");
    type_password(&mut prompter, &log, "guess");
    let ready_before = log.0.borrow().ready.len();
    let (card, typed) = log.0.borrow().checks[0].clone();
    assert_eq!(typed, "guess");
    prompter
        .command(Command::Checked(card, false, Zeroizing::new(typed)))
        .unwrap();
    assert_eq!(
        log.0.borrow().ready.len(),
        ready_before,
        "nothing goes to the daemon"
    );
    assert_eq!(log.0.borrow().sent.last().unwrap()["type"], "error");
    type_password(&mut prompter, &log, "right");
    prompter
        .command(Command::Checked(card, true, Zeroizing::new("right".into())))
        .unwrap();
    assert_eq!(daemon.answer(&log), ("yes".into(), Some("right".into())));
}

#[test]
fn a_chosen_password_skips_the_account_check() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon
        .perform(
            &mut prompter,
            "password",
            &[("password-new", Variant::from(true))],
        )
        .unwrap();
    let (card, prompt) = (log.0.borrow().shown[0], prompt_of(&log));
    prompter
        .command(Command::Ui(
            card,
            ui::Input::Chosen {
                prompt,
                text: "own one".into(),
            },
        ))
        .unwrap();
    assert!(log.0.borrow().checks.is_empty());
    assert_eq!(daemon.answer(&log), ("yes".into(), Some("own one".into())));
}

#[test]
fn one_caller_at_a_time_and_vanished_callers_leave() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let first = Daemon::begin(&mut prompter, &log, ":1.5");
    prompter.command(Command::Begin(caller(":1.6"))).unwrap();
    assert_eq!(log.0.borrow().ready.len(), 1, "the second waits");
    assert!(prompter.command(Command::Begin(caller(":1.6"))).is_err());
    let stranger = Daemon {
        exchange: Exchange::new().unwrap(),
        caller: caller(":1.9"),
    };
    assert!(stranger.perform(&mut prompter, "password", &[]).is_err());
    assert!(first.perform(&mut prompter, "bogus", &[]).is_err());
    prompter.command(Command::Vanished(":1.5".into())).unwrap();
    let ready = log.0.borrow().ready.clone();
    assert_eq!(ready.len(), 2);
    assert_eq!(ready[1].0.name, ":1.6");
}

#[test]
fn a_hint_names_the_app_but_never_an_unknown_one() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon
        .perform(
            &mut prompter,
            "password",
            &[(
                "caller-window",
                Variant::from("denial:app=dev.denial.Speech;for=aka"),
            )],
        )
        .unwrap();
    let request = log.0.borrow().sent[0].clone();
    assert_eq!(
        (request["app"].as_str(), request["for"].as_str()),
        (Some("Dictation"), Some("aka"))
    );
}

#[test]
fn a_new_prompt_from_the_same_daemon_ends_its_answered_one() {
    let log = Record::default();
    let mut prompter = Prompter::new(log.clone(), Some(marker()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon.perform(&mut prompter, "password", &[]).unwrap();
    type_password(&mut prompter, &log, "right");
    assert_eq!(daemon.answer(&log).0, "yes");
    let next = Caller {
        name: ":1.5".into(),
        path: "/org/gnome/keyring/Prompt/p2".into(),
    };
    prompter.command(Command::Begin(next.clone())).unwrap();
    let log = log.0.borrow();
    assert_eq!(log.done.last(), Some(&daemon.caller));
    assert_eq!(log.ready.last().unwrap().0, next);
}

#[test]
fn after_a_restart_the_card_says_so_and_later_holds_nothing_back() {
    let log = Record::default();
    let marker = marker();
    let hint = marker.parent().unwrap().join("after-restart");
    denial_keyring::declined::set_at(&hint).unwrap();
    let mut prompter = Prompter::new(log.clone(), Some(marker.clone()));
    let mut daemon = Daemon::begin(&mut prompter, &log, ":1.5");
    daemon.perform(&mut prompter, "password", &[]).unwrap();
    assert_eq!(log.0.borrow().sent[0]["restart"], true);
    assert!(!hint.exists(), "the hint is used up");
    let card = log.0.borrow().shown[0];
    prompter
        .command(Command::Ui(card, ui::Input::Cancel))
        .unwrap();
    assert_eq!(daemon.answer(&log), ("no".into(), None));
    assert!(
        !denial_keyring::declined::is_set_at(&marker),
        "Later is not Cancel"
    );
    prompter
        .command(Command::Stop(daemon.caller.clone()))
        .unwrap();
    // The next prompt is an app's: no hint, the usual words.
    let next = Daemon::begin(&mut prompter, &log, ":1.6");
    next.perform(&mut prompter, "password", &[]).unwrap();
    assert_eq!(log.0.borrow().sent.last().unwrap()["restart"], false);
}
