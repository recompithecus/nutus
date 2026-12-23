//! The keyring, through the Secret Service (`org.freedesktop.secrets` on
//! the session bus), whichever daemon serves it: whether it exists and is
//! locked, Lock now and Unlock, the keys Settings saved, and saving and
//! removing one.
//!
//! A key is saved as an item of the default collection with the attributes
//! `service` (`denial-ai`), `account` (the provider's id) and `last4`, its
//! last four characters, which are not secret: Settings draws "ends 4f2a"
//! from the attribute and never reads a key back. A key travels to the
//! daemon sealed in the `dh-ietf1024-sha256-aes128-cbc-pkcs7` session
//! (`denial_keyring::session`), never as plain text on the bus.
//!
//! Every call blocks: run them off the main thread.
//!
//! Which password the keyring takes is `denial_keyring::rule`'s: where the
//! PIN opens it, Create keyring and the move use the PIN (`to_pin`).

// Saving and removing keys serve AI providers alone.
#![cfg_attr(not(feature = "ai-providers"), allow(dead_code))]

mod sealed;
pub mod to_pin;
pub use sealed::{REFUSED, UNSUPPORTED};

use std::collections::HashMap;
use std::time::Duration;

use denial_keyring::session::{ALGORITHM, Session};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const NAME: &str = "org.freedesktop.secrets";
const ROOT: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";
/// The `service` attribute of the AI providers' keys.
pub const AI_SERVICE: &str = "denial-ai";
/// How long a prompt may wait for the person.
const PROMPT_WAIT: Duration = Duration::from_secs(300);

/// How the keyring stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// No Secret Service on the bus.
    Unavailable,
    /// No default collection yet: the first saved key creates it.
    Missing,
    Locked,
    Unlocked,
}

/// A key Settings saved, as its attributes say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub service: String,
    pub account: String,
    pub last4: String,
    /// The item's label: the provider's name for an AI key.
    pub label: String,
}

/// What a prompt ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Cancelled, or three wrong passwords.
    Dismissed,
}

pub type Result<T> = std::result::Result<T, String>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn bus() -> Result<Connection> {
    Connection::session().map_err(error)
}

fn service(bus: &Connection) -> Result<Proxy<'static>> {
    Proxy::new(bus, NAME, ROOT, SERVICE).map_err(error)
}

/// The default collection, if there is one.
fn default(bus: &Connection) -> Result<Option<OwnedObjectPath>> {
    let path: OwnedObjectPath = service(bus)?
        .call("ReadAlias", &("default",))
        .map_err(error)?;
    Ok((path.as_str() != "/").then_some(path))
}

/// The keyring's state now.
pub fn state() -> State {
    let Ok(bus) = bus() else {
        return State::Unavailable;
    };
    match default(&bus) {
        Err(_) => State::Unavailable,
        Ok(None) => State::Missing,
        Ok(Some(path)) => {
            let locked = Proxy::new(&bus, NAME, path.as_str(), COLLECTION)
                .and_then(|p| p.get_property::<bool>("Locked"));
            match locked {
                Ok(true) => State::Locked,
                Ok(false) => State::Unlocked,
                Err(_) => State::Unavailable,
            }
        }
    }
}

/// Locks the default collection: Lock now.
pub fn lock() -> Result<()> {
    say("keyring lock: Lock now");
    let bus = bus()?;
    let path = default(&bus)?.ok_or("There is no keyring yet")?;
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = service(&bus)?
        .call("Lock", &(vec![&path],))
        .map_err(error)?;
    run_prompt(&bus, &prompt, "").map(drop)
}

/// Unlocks the default collection: Unlock. It clears the declined marker
/// first, as the decision says: Unlock in Settings lets the keyring ask
/// again after a Cancel.
pub fn unlock(window: &str) -> Result<Outcome> {
    say("keyring unlock: start");
    let _ = denial_keyring::declined::clear();
    let bus = bus()?;
    let path = default(&bus)?.ok_or("There is no keyring yet")?;
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = service(&bus)?
        .call("Unlock", &(vec![&path],))
        .map_err(error)?;
    run_prompt(&bus, &prompt, window)
}

/// Runs a Secret Service prompt and waits for it; no prompt is done.
fn run_prompt(bus: &Connection, prompt: &OwnedObjectPath, window: &str) -> Result<Outcome> {
    if prompt.as_str() == "/" {
        return Ok(Outcome::Done);
    }
    let proxy = Proxy::new(bus, NAME, prompt.as_str(), PROMPT).map_err(error)?;
    // Subscribe before Prompt: a prompt may complete at once.
    let mut completed = proxy.receive_signal("Completed").map_err(error)?;
    proxy
        .call::<_, _, ()>("Prompt", &(window,))
        .map_err(error)?;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(completed.next());
    });
    let Ok(Some(message)) = receiver.recv_timeout(PROMPT_WAIT) else {
        let _ = proxy.call::<_, _, ()>("Dismiss", &());
        return Ok(Outcome::Dismissed);
    };
    let (dismissed, _): (bool, OwnedValue) = message.body().deserialize().map_err(error)?;
    Ok(if dismissed {
        Outcome::Dismissed
    } else {
        Outcome::Done
    })
}

/// The default collection, created when there is none: the daemon asks
/// for its password through the keyring prompter (the account password,
/// checked with PAM, or one of its own).
fn ensure_default(bus: &Connection, window: &str) -> Result<OwnedObjectPath> {
    if let Some(path) = default(bus)? {
        return Ok(path);
    }
    if denial_keyring::rule::keyring() != denial_keyring::rule::Keyring::Account {
        // The PIN opens it here: Settings makes it with the PIN, never the card.
        return Err(NO_KEYRING.into());
    }
    say("keyring create: start (no default collection)");
    let properties = HashMap::from([(
        "org.freedesktop.Secret.Collection.Label",
        Value::from(to_pin::PIN_ID),
    )]);
    let (path, prompt): (OwnedObjectPath, OwnedObjectPath) = service(bus)?
        .call("CreateCollection", &(properties, "default"))
        .map_err(|e| fail("keyring create: CreateCollection", e))?;
    if path.as_str() != "/" {
        say(&format!("keyring create: created {path} without a prompt"));
        return Ok(path);
    }
    say(&format!("keyring create: prompt {prompt}"));
    let outcome =
        run_prompt(bus, &prompt, window).map_err(|e| fail("keyring create: prompt", e))?;
    say(&format!("keyring create: prompt result {outcome:?}"));
    if outcome == Outcome::Dismissed {
        return Err(NOT_CREATED.into());
    }
    let created = default(bus)?
        .ok_or_else(|| fail("keyring create", "no default collection after the prompt"))?;
    say(&format!("keyring create: done, {created}"));
    Ok(created)
}

/// Creates the default collection: Create keyring on the Keyring page, the
/// same way the first saved key does. The daemon asks for its password
/// through the keyring prompter (the account password, checked with PAM,
/// or one of its own).
pub fn create(window: &str) -> Result<Outcome> {
    let bus = bus().map_err(|e| fail("keyring create: session bus", e))?;
    match ensure_default(&bus, window) {
        Ok(_) => Ok(Outcome::Done),
        Err(e) if e == NOT_CREATED => Ok(Outcome::Dismissed),
        Err(e) => Err(e),
    }
}

const NOT_CREATED: &str = "The keyring was not created";
/// Saving a key where the PIN opens the keyring and there is none yet.
pub const NO_KEYRING: &str = "There is no keyring yet: create it on the Keyring page";

fn say(message: &str) {
    crate::journal::log(crate::journal::Priority::Info, message);
}

/// Logs a failed step and gives its error back.
fn fail(step: &str, e: impl std::fmt::Display) -> String {
    let e = e.to_string();
    crate::journal::log(crate::journal::Priority::Warning, &format!("{step}: {e}"));
    e
}

/// The last four characters of a key: what Settings shows of it.
pub fn last4(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

/// Saves `key` for provider `account` (an item labelled `label`),
/// replacing the one it had; creates or unlocks the keyring first, asking
/// through the prompter. Returns the reference the providers file keeps.
pub fn save(account: &str, label: &str, key: &str, window: &str) -> Result<String> {
    let bus = bus()?;
    let collection = ensure_default(&bus, window)?;
    let locked = Proxy::new(&bus, NAME, collection.as_str(), COLLECTION)
        .and_then(|p| p.get_property::<bool>("Locked"))
        .map_err(error)?;
    if locked && unlock(window)? == Outcome::Dismissed {
        return Err("The keyring stayed locked".into());
    }
    let mut session = Session::new().map_err(error)?;
    let (output, path): (OwnedValue, OwnedObjectPath) = service(&bus)?
        .call(
            "OpenSession",
            &(ALGORITHM, Value::from(session.public().to_vec())),
        )
        .map_err(error)?;
    let theirs: Vec<u8> = output.try_into().map_err(error)?;
    session.open(&theirs).map_err(error)?;
    let sealed = session.seal(key.trim().as_bytes()).map_err(error)?;
    let ending = last4(key);
    let attributes = HashMap::from([
        ("service", AI_SERVICE),
        ("account", account),
        ("last4", ending.as_str()),
    ]);
    let properties = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Value::from(label)),
        (
            "org.freedesktop.Secret.Item.Attributes",
            Value::from(attributes),
        ),
    ]);
    let secret = (
        ObjectPath::try_from(path.as_str()).map_err(error)?,
        sealed.iv,
        sealed.value,
        "text/plain",
    );
    let created: zbus::Result<(OwnedObjectPath, OwnedObjectPath)> =
        Proxy::new(&bus, NAME, collection.as_str(), COLLECTION)
            .and_then(|p| p.call("CreateItem", &(properties, secret, true)));
    close(&bus, &path);
    created.map_err(error)?;
    Ok(format!("secret-service:{AI_SERVICE}/{account}"))
}

fn close(bus: &Connection, session: &OwnedObjectPath) {
    let _ = bus.call_method(
        Some(NAME),
        session.as_str(),
        Some("org.freedesktop.Secret.Session"),
        "Close",
        &(),
    );
}

/// Every item in the keyring, from its attributes alone: the AI providers'
/// keys by their `service`, other apps' items besides. Works while the
/// keyring is locked where the daemon allows a search then.
pub fn saved() -> Result<Vec<Saved>> {
    let bus = bus()?;
    if default(&bus)?.is_none() {
        return Ok(Vec::new());
    }
    // Every item: the AI providers' by their service, the rest as other apps'.
    let query: HashMap<&str, &str> = HashMap::new();
    let (unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = service(&bus)?
        .call("SearchItems", &(query,))
        .map_err(error)?;
    let items: Vec<OwnedObjectPath> = unlocked.into_iter().chain(locked).collect();
    let mut saved = Vec::new();
    for item in items {
        let proxy = Proxy::new(&bus, NAME, item.as_str(), ITEM).map_err(error)?;
        let attributes: HashMap<String, String> =
            proxy.get_property("Attributes").map_err(error)?;
        let label: String = proxy.get_property("Label").unwrap_or_default();
        let get = |k: &str| attributes.get(k).cloned().unwrap_or_default();
        saved.push(Saved {
            service: get("service"),
            account: get("account"),
            last4: get("last4"),
            label,
        });
    }
    saved.sort_by(|a, b| a.account.cmp(&b.account));
    Ok(saved)
}

/// Removes the key of provider `account`.
pub fn remove(account: &str) -> Result<()> {
    let bus = bus()?;
    let Some(collection) = default(&bus)? else {
        return Ok(());
    };
    let query = HashMap::from([("service", AI_SERVICE), ("account", account)]);
    let items: Vec<OwnedObjectPath> = Proxy::new(&bus, NAME, collection.as_str(), COLLECTION)
        .and_then(|p| p.call("SearchItems", &(query,)))
        .map_err(error)?;
    for item in items {
        let prompt: OwnedObjectPath = Proxy::new(&bus, NAME, item.as_str(), ITEM)
            .and_then(|p| p.call("Delete", &()))
            .map_err(error)?;
        run_prompt(&bus, &prompt, "")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_four_show() {
        assert_eq!(last4("sk-proj-abc4f2a"), "4f2a");
        assert_eq!(last4(" ab "), "ab");
        assert_eq!(last4(""), "");
    }

    /// Run by `tests/keyring-settings.sh` on a private bus with
    /// gnome-keyring and the agent's prompter.
    #[test]
    #[ignore = "needs a private bus with a keyring"]
    fn saves_a_key_sealed_and_reads_only_its_ending() {
        assert!(std::env::var("KEYRING_LIVE").is_ok());
        let reference = save("openai", "OpenAI (personal)", "sk-test-9c1e", "").unwrap();
        assert_eq!(reference, "secret-service:denial-ai/openai");
        let saved = saved().unwrap();
        assert_eq!(
            saved,
            vec![Saved {
                service: AI_SERVICE.into(),
                account: "openai".into(),
                last4: "9c1e".into(),
                label: "OpenAI (personal)".into(),
            }]
        );
        lock().unwrap();
        assert_eq!(state(), State::Locked);
        remove("openai").unwrap_or_default();
    }
}
