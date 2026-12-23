//! Against gnome-keyring on a private bus (`tests/keyring-pin.sh`). Each
//! test is one process; the script runs them in turn. Test secrets only.

use std::collections::HashMap;

use zbus::blocking::Proxy;
use zbus::zvariant::{OwnedObjectPath, Value};

use super::super::{COLLECTION, NAME, bus, default, service};
use super::*;

const ACCOUNT: &str = "account-pass";
const PIN: &str = "2580";

/// The rule as on a phone with the PAM service: `PAM_DIR` holds `denial-pin`.
fn rule() -> denial_keyring::rule::Keyring {
    let state = Paths::current().unwrap().state_dir().to_path_buf();
    Paths {
        pam_dirs: vec![std::env::var("PAM_DIR").unwrap().into()],
        state,
    }
    .keyring()
}

fn live() {
    assert!(
        std::env::var("KEYRING_LIVE").is_ok(),
        "run through tests/keyring-pin.sh"
    );
}

fn add(
    bus: &zbus::blocking::Connection,
    channel: &Channel,
    collection: &OwnedObjectPath,
    label: &str,
    account: &str,
    secret: &[u8],
    content_type: &str,
) {
    let attributes = HashMap::from([("service", "denial-ai"), ("account", account)]);
    let properties = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Value::from(label)),
        (
            "org.freedesktop.Secret.Item.Attributes",
            Value::from(attributes),
        ),
    ]);
    Proxy::new(bus, NAME, collection.as_str(), COLLECTION)
        .unwrap()
        .call::<_, _, (OwnedObjectPath, OwnedObjectPath)>(
            "CreateItem",
            &(
                properties,
                channel.seal(secret, content_type).unwrap(),
                false,
            ),
        )
        .unwrap();
}

fn expected() -> Vec<(String, String, Vec<u8>, String)> {
    vec![
        (
            "OpenAI (personal)".into(),
            "openai".into(),
            b"sk-test-9c1e".to_vec(),
            "text/plain".into(),
        ),
        (
            "aka".into(),
            "aka".into(),
            b"sk-test-4f2a".to_vec(),
            "text/plain".into(),
        ),
        // Stored as application/octet-stream: gnome-keyring 50 keeps no
        // content type and gives every secret back as text/plain.
        (
            "blob".into(),
            "blob".into(),
            vec![0, 1, 2, 255],
            "text/plain".into(),
        ),
    ]
}

/// The default keyring's items, opened with `password`.
fn default_items(password: &str) -> Vec<(String, String, Vec<u8>, String)> {
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    let d = default(&bus).unwrap().expect("a default keyring");
    lock_one(&bus, &d).unwrap();
    channel.unlock(&d, password).unwrap();
    let mut all: Vec<_> = items(&bus, &channel, &d)
        .unwrap()
        .into_iter()
        .map(|k| {
            (
                k.label,
                k.attributes["account"].clone(),
                k.secret,
                k.content_type,
            )
        })
        .collect();
    all.sort();
    all
}

#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_setup_the_old_keyring() {
    live();
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    let old = channel.create("Login", ACCOUNT).unwrap();
    assert_eq!(old.as_str(), "/org/freedesktop/secrets/collection/Login");
    set_default(&bus, &old).unwrap();
    for (label, account, secret, _) in expected() {
        let content_type = if label == "blob" {
            "application/octet-stream"
        } else {
            "text/plain"
        };
        add(
            &bus,
            &channel,
            &old,
            &label,
            &account,
            &secret,
            content_type,
        );
    }
    assert_eq!(default_items(ACCOUNT), expected());
}

/// MOVE_STOP names a step: the process aborts there, as a kill would.
#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_move() {
    live();
    let stop = std::env::var("MOVE_STOP").ok();
    let result = move_to_pin(ACCOUNT, PIN, None, &|step| {
        if stop.as_deref() == Some(format!("{step:?}").as_str()) {
            eprintln!("stopping at {step:?}");
            std::process::abort();
        }
        Ok(())
    });
    result.unwrap();
}

/// The keyring service hangs at MOVE_HANG (SIGSTOP): the move ends with an
/// error within the bounded calls, the old keyring still the default. The
/// service goes on after.
#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_move_hangs() {
    live();
    let hang = std::env::var("MOVE_HANG").unwrap();
    let bus = bus().unwrap();
    let dbus = zbus::blocking::fdo::DBusProxy::new(&bus).unwrap();
    let name = zbus::names::BusName::try_from(NAME).unwrap();
    let pid = dbus.get_connection_unix_process_id(name).unwrap() as libc::pid_t;
    let began = std::time::Instant::now();
    let result = move_to_pin(ACCOUNT, PIN, None, &|step| {
        if format!("{step:?}") == hang {
            eprintln!("stopping the keyring service at {step:?}");
            // SAFETY: a signal to the test's own keyring daemon.
            unsafe { libc::kill(pid, libc::SIGSTOP) };
        }
        Ok(())
    });
    // SAFETY: as above.
    unsafe { libc::kill(pid, libc::SIGCONT) };
    let took = began.elapsed();
    eprintln!("complete: the move ended in {} s: {result:?}", took.as_secs());
    assert!(result.is_err(), "a hung service ends the move");
    assert!(took < LIMIT, "within the limit");
}

/// After any stop: one complete keyring is the default.
#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_one_complete_keyring() {
    live();
    let bus = bus().unwrap();
    let d = default(&bus).unwrap().expect("a default keyring");
    let password = if d == collection_path(PIN_ID) {
        PIN
    } else {
        ACCOUNT
    };
    assert_eq!(default_items(password), expected(), "default {d}");
    eprintln!(
        "complete: {d} with the {}",
        if password == PIN {
            "PIN"
        } else {
            "account password"
        }
    );
}

#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_moved() {
    live();
    let bus = bus().unwrap();
    assert_eq!(default(&bus).unwrap(), Some(collection_path(PIN_ID)));
    assert!(
        !exists(&bus, &collection_path("Login")).unwrap(),
        "the old keyring is gone"
    );
    let all: Vec<OwnedObjectPath> = service(&bus).unwrap().get_property("Collections").unwrap();
    assert_eq!(
        all.iter()
            .filter(|c| !c.as_str().ends_with("/session"))
            .count(),
        1,
        "{all:?}"
    );
    assert_eq!(default_items(PIN), expected());
    let paths = Paths::current().unwrap();
    assert_eq!(rule(), denial_keyring::rule::Keyring::Pin);
    assert!(Backup::in_state(paths.state_dir()).exists());
}

/// ChangeWithMasterPassword over the encrypted session, locked and open.
#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_change_follows_the_pin() {
    live();
    let bus = bus().unwrap();
    let channel = Channel::open(&bus).unwrap();
    let d = default(&bus).unwrap().unwrap();
    // A wrong original is refused, locked or open.
    lock_one(&bus, &d).unwrap();
    assert_eq!(
        channel.change(&d, "0000", "1357").unwrap_err(),
        super::super::sealed::REFUSED
    );
    channel.unlock(&d, PIN).unwrap();
    assert_eq!(
        channel.change(&d, "0000", "1357").unwrap_err(),
        super::super::sealed::REFUSED
    );
    // The PIN changes; the keyring follows.
    std::fs::write(
        Paths::current().unwrap().state_dir().join("lock-pin"),
        b"record-2",
    )
    .unwrap();
    change(PIN, "1357", true).unwrap();
    assert_eq!(rule(), denial_keyring::rule::Keyring::Pin);
    assert_eq!(default_items("1357"), expected());
    // The PIN goes: back to the account password.
    std::fs::remove_file(Paths::current().unwrap().state_dir().join("lock-pin")).unwrap();
    change("1357", ACCOUNT, false).unwrap();
    assert_eq!(rule(), denial_keyring::rule::Keyring::Account);
    assert_eq!(default_items(ACCOUNT), expected());
}

/// A forgotten PIN: the copy comes back under the account password, then
/// Reset removes the keyring.
#[test]
#[ignore = "live: tests/keyring-pin.sh"]
fn live_forgotten_pin() {
    live();
    restore_copy().unwrap();
    assert!(
        !Backup::in_state(Paths::current().unwrap().state_dir()).exists(),
        "the copy is the keyring again"
    );
    let bus = bus().unwrap();
    assert_eq!(default(&bus).unwrap(), Some(collection_path("Login")));
    assert!(!exists(&bus, &collection_path(PIN_ID)).unwrap());
    let dir = keyrings_dir().unwrap();
    assert!(
        !dir.join("login.keyring").exists(),
        "the PIN keyring file is gone"
    );
    assert_eq!(default_items(ACCOUNT), expected());
    let d = default(&bus).unwrap().unwrap();
    lock_one(&bus, &d).unwrap();
    reset().unwrap();
    assert_eq!(default(&bus).unwrap(), None, "reset, even while locked");
    assert!(
        !dir.join("Login.keyring").exists(),
        "the reset keyring file is gone"
    );
}
