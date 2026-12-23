//! The prompter against a real keyring daemon, on a private session bus:
//! `tests/keyring-live.sh` starts dbus-run-session and gnome-keyring, then
//! this test (ignored elsewhere). The card is scripted: it types the next
//! password from a list. PAM is scripted too: the account password is
//! `account-pass`.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value as Variant};
use zeroize::Zeroizing;

use super::bus::{Inbox, Out, serve_bus};
use super::{Caller, Card, Command, Effects, ui};

const ACCOUNT: &str = "account-pass";

#[derive(Clone, Default)]
struct Script {
    typed: Arc<Mutex<VecDeque<&'static str>>>,
    shown: Arc<Mutex<u32>>,
    /// What each request said opens the keyring.
    words: Arc<Mutex<Vec<String>>>,
}

struct Scripted {
    script: Script,
    inbox: Inbox,
    out: Sender<Out>,
}

struct Typist {
    id: u64,
    script: Script,
    inbox: Inbox,
    prompt: Mutex<u64>,
}

impl Card for Typist {
    fn send(&self, message: Value) {
        if let Some(prompt) = message["prompt"].as_u64() {
            *self.prompt.lock().unwrap() = prompt;
        }
        if !matches!(message["type"].as_str(), Some("request" | "error")) {
            return;
        }
        if let Some(word) = message["word"].as_str() {
            self.script.words.lock().unwrap().push(word.to_owned());
        }
        let prompt = *self.prompt.lock().unwrap();
        let input = match self.script.typed.lock().unwrap().pop_front() {
            Some(text) => ui::Input::Response {
                prompt,
                text: text.into(),
            },
            None => ui::Input::Cancel,
        };
        let _ = self.inbox.send((Command::Ui(self.id, input), None));
    }
}

impl Effects for Scripted {
    fn ready(
        &mut self,
        caller: &Caller,
        reply: &str,
        props: HashMap<String, OwnedValue>,
        exchange: String,
    ) {
        let _ = self
            .out
            .send(Out::Ready(caller.clone(), reply.into(), props, exchange));
    }
    fn done(&mut self, caller: &Caller) {
        let _ = self.out.send(Out::Done(caller.clone()));
    }
    fn show(&mut self, id: u64) -> Result<Box<dyn Card>, String> {
        *self.script.shown.lock().unwrap() += 1;
        Ok(Box::new(Typist {
            id,
            script: self.script.clone(),
            inbox: self.inbox.clone(),
            prompt: Mutex::new(0),
        }))
    }
    fn check(&mut self, id: u64, password: Zeroizing<String>) {
        let ok = password.as_str() == ACCOUNT;
        let _ = self.inbox.send((Command::Checked(id, ok, password), None));
    }
}

const SECRETS: &str = "org.freedesktop.secrets";

/// Runs `prompt` (a Secret Service prompt path) and waits for its
/// Completed: whether it was dismissed.
fn complete(bus: &Connection, prompt: &OwnedObjectPath) -> bool {
    if prompt.as_str() == "/" {
        return false;
    }
    let proxy = Proxy::new(
        bus,
        SECRETS,
        prompt.as_str(),
        "org.freedesktop.Secret.Prompt",
    )
    .unwrap();
    let mut completed = proxy.receive_signal("Completed").unwrap();
    proxy.call::<_, _, ()>("Prompt", &("",)).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(completed.next());
    });
    let message = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the prompt completes")
        .unwrap();
    let (dismissed, _): (bool, OwnedValue) = message.body().deserialize().unwrap();
    dismissed
}

fn locked(bus: &Connection, collection: &OwnedObjectPath) -> bool {
    Proxy::new(
        bus,
        SECRETS,
        collection.as_str(),
        "org.freedesktop.Secret.Collection",
    )
    .unwrap()
    .get_property("Locked")
    .unwrap()
}

#[test]
#[ignore = "needs tests/keyring-live.sh: a private bus with gnome-keyring"]
fn gnome_keyring_through_the_prompter() {
    assert!(
        std::env::var("KEYRING_LIVE").is_ok(),
        "run through tests/keyring-live.sh"
    );
    let script = Script::default();
    let scripted = script.clone();
    std::thread::spawn(move || {
        serve_bus(|inbox, out| Scripted {
            script: scripted,
            inbox,
            out,
        })
        .unwrap();
    });
    std::thread::sleep(Duration::from_millis(300));
    let bus = Connection::session().unwrap();
    let service = Proxy::new(
        &bus,
        SECRETS,
        "/org/freedesktop/secrets",
        "org.freedesktop.Secret.Service",
    )
    .unwrap();
    let marker = denial_keyring::declined::path().unwrap();

    // Create: a wrong account password is refused before the daemon sees it.
    script.typed.lock().unwrap().extend(["not-mine", ACCOUNT]);
    let label = HashMap::from([(
        "org.freedesktop.Secret.Collection.Label",
        Variant::from("Login"),
    )]);
    let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = service
        .call("CreateCollection", &(label, "default"))
        .unwrap();
    assert!(!complete(&bus, &prompt), "created");
    let collection: OwnedObjectPath = service.call("ReadAlias", &("default",)).unwrap();
    assert_ne!(collection.as_str(), "/");
    eprintln!("created {collection}");

    eprintln!("live: Unlock with the right password.");
    // Unlock with the right password.
    let _: (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Lock", &(vec![&collection],)).unwrap();
    assert!(locked(&bus, &collection));
    script.typed.lock().unwrap().push_back(ACCOUNT);
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(!complete(&bus, &prompt));
    assert!(!locked(&bus, &collection), "the right password unlocks");

    eprintln!("live: Three wrong passwords: dismissed, and later prompts are held back.");
    // Three wrong passwords: dismissed, and later prompts are held back.
    let _: (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Lock", &(vec![&collection],)).unwrap();
    script.typed.lock().unwrap().extend(["a", "b", "c"]);
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(complete(&bus, &prompt), "three wrong passwords dismiss");
    assert!(locked(&bus, &collection));
    assert!(denial_keyring::declined::is_set_at(&marker));
    let shown = *script.shown.lock().unwrap();
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(complete(&bus, &prompt), "held back");
    assert_eq!(
        *script.shown.lock().unwrap(),
        shown,
        "no card while held back"
    );

    eprintln!("live: A screen unlock (or Unlock in Settings) clears the marker.");
    // A screen unlock (or Unlock in Settings) clears the marker.
    denial_keyring::declined::clear_at(&marker).unwrap();
    script.typed.lock().unwrap().push_back(ACCOUNT);
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(!complete(&bus, &prompt));
    assert!(!locked(&bus, &collection));

    eprintln!("live: Cancel: dismissed and held back.");
    // Cancel: dismissed and held back.
    let _: (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Lock", &(vec![&collection],)).unwrap();
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(complete(&bus, &prompt), "cancel dismisses");
    assert!(denial_keyring::declined::is_set_at(&marker));
    // After a restart: Denial leaves its hint and unlocks; the screen unlock
    // cleared the marker. Later dismisses and holds nothing back.
    eprintln!("live: After a restart, Later.");
    denial_keyring::declined::clear_at(&marker).unwrap();
    denial_keyring::declined::set_at(&marker.with_file_name("after-restart")).unwrap();
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(complete(&bus, &prompt), "Later dismisses");
    assert!(
        !denial_keyring::declined::is_set_at(&marker),
        "Later holds nothing back"
    );
    // And with the account password it unlocks.
    denial_keyring::declined::set_at(&marker.with_file_name("after-restart")).unwrap();
    script.typed.lock().unwrap().push_back(ACCOUNT);
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![&collection],)).unwrap();
    assert!(!complete(&bus, &prompt));
    assert!(!locked(&bus, &collection), "the restart step unlocks");
    eprintln!(
        "live: create, unlock, three wrong, held back, cancel, after a restart: all as expected"
    );
    if std::env::var("KEYRING_LIVE_PIN").is_ok() {
        where_the_pin_opens_it(&bus, &service, &collection, &script);
    }
}

/// Where the PIN opens the keyring (`tests/keyring-live.sh pin` sets the
/// rule up): the card asks for the PIN, and once a prompt is done with the
/// keyring open, the copy kept from another boot goes.
fn where_the_pin_opens_it(
    bus: &Connection,
    service: &Proxy,
    collection: &OwnedObjectPath,
    script: &Script,
) {
    use denial_keyring::{backup::Backup, rule};
    assert_eq!(rule::keyring(), rule::Keyring::Pin, "the rule is set up");
    let copy = Backup::in_state(rule::Paths::current().unwrap().state_dir());
    // The first unlock above already took the script's copy; keep another.
    let file = std::env::temp_dir().join(format!("keyring-live-{}", std::process::id()));
    std::fs::write(&file, b"copy").unwrap();
    copy.keep(&file, "another-boot").unwrap();
    std::fs::remove_file(&file).unwrap();
    script.words.lock().unwrap().clear();
    let _: (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Lock", &(vec![collection],)).unwrap();
    script.typed.lock().unwrap().push_back(ACCOUNT);
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
        service.call("Unlock", &(vec![collection],)).unwrap();
    assert!(!complete(bus, &prompt));
    assert!(!locked(bus, collection));
    assert_eq!(
        *script.words.lock().unwrap(),
        ["PIN"],
        "the card asks for the PIN"
    );
    for _ in 0..30 {
        if !copy.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        !copy.exists(),
        "the copy goes once the PIN opened the keyring"
    );
    eprintln!("live: where the PIN opens it: the card asks for the PIN, and the old copy goes");
}
