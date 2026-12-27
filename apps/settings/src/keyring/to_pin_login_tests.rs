//! The move when a `login` keyring is already there, as on asama after the
//! install: the PIN hand-off made it at a PIN unlock, empty, and an app may
//! have saved in it. Against gnome-keyring on a private bus
//! (`tests/keyring-login.sh`); each scenario starts from a fresh daemon.
//! Test secrets only.

use std::collections::HashMap;

use zbus::blocking::Proxy;
use zbus::zvariant::{OwnedObjectPath, Value};

use super::super::{COLLECTION, NAME, bus, default};
use super::*;

const ACCOUNT: &str = "account-pass";
const PIN: &str = "2580";
const OLDER_PIN: &str = "1111";

fn live() {
    assert!(std::env::var("KEYRING_LIVE").is_ok(), "run through tests/keyring-login.sh");
}

fn put(collection: &OwnedObjectPath, label: &str, account: &str, secret: &str) {
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    let attributes = HashMap::from([("service", "denial-ai"), ("account", account)]);
    let properties = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Value::from(label)),
        ("org.freedesktop.Secret.Item.Attributes", Value::from(attributes)),
    ]);
    Proxy::new(&bus, NAME, collection.as_str(), COLLECTION)
        .unwrap()
        .call::<_, _, (OwnedObjectPath, OwnedObjectPath)>(
            "CreateItem",
            &(properties, channel.seal(secret.as_bytes(), "text/plain").unwrap(), false),
        )
        .unwrap();
}

/// (label, account, secret, older-copy) of every item in `collection`.
fn held(collection: &OwnedObjectPath, password: &str) -> Vec<(String, String, String, bool)> {
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    lock_one(&bus, collection).unwrap();
    channel.unlock(collection, password).unwrap();
    let mut all: Vec<_> = entries(&bus, &channel, collection)
        .unwrap()
        .into_iter()
        .map(|e| {
            (
                e.label.clone(),
                e.attributes["account"].clone(),
                String::from_utf8(e.secret.clone()).unwrap(),
                e.attributes.get(merge::MARK.0).is_some(),
            )
        })
        .collect();
    all.sort();
    all
}

fn row(label: &str, account: &str, secret: &str, older: bool) -> (String, String, String, bool) {
    (label.into(), account.into(), secret.into(), older)
}

/// SCENARIO sets up: `Login` (account password, the default) with aka and
/// openai, and a `login` as the hand-off leaves it: `empty` (with the PIN),
/// `items` (with the PIN: an app's item, and both an older and a newer
/// rival of Login's two), `other` (an older PIN, an app's item),
/// `other-empty` (an older PIN, nothing).
#[test]
#[ignore = "live: tests/keyring-login.sh"]
fn live_login_setup() {
    live();
    let scenario = std::env::var("SCENARIO").unwrap();
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    let target = collection_path(PIN_ID);
    let login_password = if scenario.starts_with("other") { OLDER_PIN } else { PIN };
    let old = channel.create("Login", ACCOUNT).unwrap();
    set_default(&bus, &old).unwrap();
    assert_eq!(channel.create(PIN_ID, login_password).unwrap(), target);
    match scenario.as_str() {
        "items" => {
            // Saved in login before Login's: Login's is newer.
            put(&target, "aka", "aka", "sk-login-older");
            put(&target, "App", "app", "sk-app");
            std::thread::sleep(std::time::Duration::from_millis(1100));
            put(&old, "aka", "aka", "sk-aka-4f2a");
            put(&old, "OpenAI (personal)", "openai", "sk-openai-9c1e");
            std::thread::sleep(std::time::Duration::from_millis(1100));
            // Saved in login after Login's: login's is newer.
            put(&target, "OpenAI (personal)", "openai", "sk-login-newer");
        }
        "other" => {
            put(&old, "aka", "aka", "sk-aka-4f2a");
            put(&old, "OpenAI (personal)", "openai", "sk-openai-9c1e");
            put(&target, "App", "app", "sk-app");
        }
        _ => {
            put(&old, "aka", "aka", "sk-aka-4f2a");
            put(&old, "OpenAI (personal)", "openai", "sk-openai-9c1e");
        }
    }
    assert_eq!(default(&bus).unwrap(), Some(old));
    eprintln!("complete: set up {scenario}");
}

/// The move, stopped (abort, as a kill) at MOVE_STOP when it is set; with
/// OTHER, given the older PIN.
#[test]
#[ignore = "live: tests/keyring-login.sh"]
fn live_login_move() {
    live();
    let stop = std::env::var("MOVE_STOP").ok();
    let other = std::env::var("OTHER").ok();
    let result = move_to_pin(ACCOUNT, PIN, other.as_deref(), &|step| {
        if stop.as_deref() == Some(format!("{step:?}").as_str()) {
            eprintln!("stopping at {step:?}");
            std::process::abort();
        }
        Ok(())
    });
    eprintln!("complete: move {result:?}");
    if std::env::var("EXPECT").as_deref() == Ok("other-pin") {
        assert_eq!(result, Err(OTHER_PIN.to_owned()));
    } else {
        result.unwrap();
    }
}

/// What SCENARIO must hold now, at STATE `before` (nothing moved, or a move
/// stopped before the switch) or `moved`.
#[test]
#[ignore = "live: tests/keyring-login.sh"]
fn live_login_check() {
    live();
    let scenario = std::env::var("SCENARIO").unwrap();
    let state = std::env::var("STATE").unwrap();
    let bus = bus().unwrap();
    let d = default(&bus).unwrap().expect("a default");
    let login = collection_path(PIN_ID);
    let ours = vec![row("OpenAI (personal)", "openai", "sk-openai-9c1e", false), row("aka", "aka", "sk-aka-4f2a", false)];
    if state == "before" {
        assert_eq!(d, collection_path("Login"), "Login stays the default");
        assert_eq!(held(&d, ACCOUNT), ours, "Login is whole");
        // login loses nothing it had; an interrupted copy may have added.
        // An older-PIN login takes the PIN only at Created.
        let opens = |p: &str| {
            let channel = Channel::open(&bus).unwrap();
            lock_one(&bus, &login).unwrap();
            channel.unlock(&login, p).is_ok()
        };
        let password = if opens(PIN) { PIN } else { OLDER_PIN };
        let now = held(&login, password);
        if scenario == "items" {
            for want in [row("App", "app", "sk-app", false)] {
                assert!(now.contains(&want), "{want:?} in {now:?}");
            }
            assert!(now.iter().any(|r| r.2 == "sk-login-older"), "login's older aka stays");
            assert!(now.iter().any(|r| r.2 == "sk-login-newer"), "login's newer openai stays");
        }
        eprintln!("complete: {scenario} before the switch: Login whole and default, login kept");
        return;
    }
    assert_eq!(d, login, "login is the default");
    assert!(!exists(&bus, &collection_path("Login")).unwrap(), "Login is gone");
    let now = held(&login, PIN);
    let want = match scenario.as_str() {
        "items" => vec![
            row("App", "app", "sk-app", false),
            // openai: login's was newer and keeps the attributes.
            row("OpenAI (personal)", "openai", "sk-login-newer", false),
            row("OpenAI (personal) (older copy)", "openai", "sk-openai-9c1e", true),
            // aka: Login's was newer; login's own stays as the older copy.
            row("aka", "aka", "sk-aka-4f2a", false),
            row("aka (older copy)", "aka", "sk-login-older", true),
        ],
        "other" => vec![
            row("App", "app", "sk-app", false),
            row("OpenAI (personal)", "openai", "sk-openai-9c1e", false),
            row("aka", "aka", "sk-aka-4f2a", false),
        ],
        _ => ours,
    };
    let mut want = want;
    want.sort();
    assert_eq!(now, want);
    let copy = Backup::in_state(Paths::current().unwrap().state_dir());
    assert!(copy.exists(), "Login's copy is kept");
    if scenario == "other-empty" {
        let also = copy.file().with_file_name("also").join("login.keyring");
        assert!(also.exists(), "the replaced empty login's file is kept");
    }
    eprintln!("complete: {scenario} moved: {} items, none lost", now.len());
}
