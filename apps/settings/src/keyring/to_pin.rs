//! Moving the keyring to the PIN, once, from Settings: the keyring Create
//! keyring made (id `Login`, the account password) cannot be opened by the
//! PIN hand-off, which opens only the keyring with id `login`. So Settings
//! makes `login` with the PIN, copies every item with its label,
//! attributes and content type, reads every item back, makes `login` the
//! default and only then removes the old keyring.
//!
//! An interruption at any step leaves one complete keyring that the
//! default names: until `login` is the default, the old keyring is the
//! default and untouched; from then on `login` holds every item, checked.
//! A second run picks up where the first stopped: a `login` keyring that is
//! not the default is a leftover of an earlier run, made with the PIN, and
//! is removed first. The old keyring file is copied to the backup before
//! anything changes. A keyring that already has the id `login` (made on a
//! machine without the rule) only changes its password.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use denial_keyring::backup::{self, Backup};
use denial_keyring::rule::Paths;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, Value};

use super::sealed::{Channel, Wire, collection_path, exists};
use super::{COLLECTION, ITEM, NAME, Result, default, error, fail, run_prompt, say, service};

/// The id the PIN hand-off opens.
pub const PIN_ID: &str = "login";

/// Where the move is; the hook sees each step as it completes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Opened,
    BackedUp,
    Cleared,
    Created,
    /// One more item copied.
    CopiedOne,
    Copied,
    Checked,
    Defaulted,
    Removed,
}

/// One item as it is kept: label, attributes, content type, secret.
#[derive(PartialEq)]
struct Kept {
    label: String,
    attributes: BTreeMap<String, String>,
    content_type: String,
    secret: Vec<u8>,
}

fn keyrings_dir() -> Option<PathBuf> {
    let var = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    Some(
        var("XDG_DATA_HOME")
            .or_else(|| var("HOME").map(|h| h.join(".local/share")))?
            .join("keyrings"),
    )
}

fn id_of(path: &OwnedObjectPath) -> &str {
    path.as_str().rsplit('/').next().unwrap_or_default()
}

/// Every item of `collection`, read through the encrypted session.
fn items(bus: &Connection, channel: &Channel, collection: &OwnedObjectPath) -> Result<Vec<Kept>> {
    let paths: Vec<OwnedObjectPath> = Proxy::new(bus, NAME, collection.as_str(), COLLECTION)
        .and_then(|p| p.get_property("Items"))
        .map_err(error)?;
    let mut kept = Vec::new();
    for item in paths {
        let proxy = Proxy::new(bus, NAME, item.as_str(), ITEM).map_err(error)?;
        let wire: Wire = proxy.call("GetSecret", &(&channel.path,)).map_err(error)?;
        let secret = channel.unseal(&wire)?;
        kept.push(Kept {
            label: proxy.get_property("Label").map_err(error)?,
            attributes: proxy
                .get_property::<HashMap<String, String>>("Attributes")
                .map_err(error)?
                .into_iter()
                .collect(),
            content_type: wire.3.clone(),
            secret: secret.to_vec(),
        });
    }
    kept.sort_by(|a, b| (&a.label, &a.attributes).cmp(&(&b.label, &b.attributes)));
    Ok(kept)
}

fn delete(bus: &Connection, collection: &OwnedObjectPath) -> Result<()> {
    let prompt: OwnedObjectPath = Proxy::new(bus, NAME, collection.as_str(), COLLECTION)
        .and_then(|p| p.call("Delete", &()))
        .map_err(error)?;
    run_prompt(bus, &prompt, "").map(drop)
}

fn lock_one(bus: &Connection, collection: &OwnedObjectPath) -> Result<()> {
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = service(bus)?
        .call("Lock", &(vec![collection],))
        .map_err(error)?;
    run_prompt(bus, &prompt, "").map(drop)
}

fn set_default(bus: &Connection, collection: &OwnedObjectPath) -> Result<()> {
    service(bus)?
        .call::<_, _, ()>("SetAlias", &("default", collection))
        .map_err(error)
}

/// Moves the keyring to `pin`, opening the old one with `account`.
pub fn move_to_pin(account: &str, pin: &str, hook: &dyn Fn(Step) -> Result<()>) -> Result<()> {
    say("keyring to PIN: start");
    let bus = bounded_bus()?;
    let channel = Channel::open(&bus)?;
    let target = collection_path(PIN_ID);
    let paths = Paths::current().ok_or("No home folder")?;
    let current = default(&bus)?;
    // Already `login` and the default: only its password changes.
    if current.as_ref() == Some(&target) && !exists(&bus, &collection_path("Login"))? {
        if let Err(e) = channel.change(&target, account, pin) {
            // A run stopped after its last step already gave it the PIN.
            lock_one(&bus, &target)?;
            if channel.unlock(&target, pin).is_err() {
                return Err(fail("keyring to PIN: change", e));
            }
        }
        paths.took_pin().map_err(error)?;
        say("keyring to PIN: done, password changed");
        return Ok(());
    }
    // The old keyring: the default when it is not `login`, else the `Login`
    // a stopped run left beside the new default.
    let old = match current {
        Some(c) if c != target => c,
        _ => collection_path("Login"),
    };
    if !exists(&bus, &old)? {
        return Err("There is no keyring to move".into());
    }
    let resuming = default(&bus)?.as_ref() == Some(&target);
    // Locked first, so the unlock proves the account password.
    lock_one(&bus, &old)?;
    channel
        .unlock(&old, account)
        .map_err(|e| fail("keyring to PIN: open the old keyring", e))?;
    hook(Step::Opened)?;
    let before = items(&bus, &channel, &old)?;
    if !resuming {
        let dir = keyrings_dir().ok_or("No data folder")?;
        let file = dir.join(format!("{}.keyring", id_of(&old)));
        Backup::in_state(paths.state_dir())
            .keep(&file, &backup::boot_id().unwrap_or_default())
            .map_err(|e| fail("keyring to PIN: backup", e))?;
        say("keyring to PIN: backed up");
        hook(Step::BackedUp)?;
        if exists(&bus, &target)? {
            // A leftover of a stopped run, made with the PIN.
            channel
                .unlock(&target, pin)
                .map_err(|e| fail("keyring to PIN: a second keyring is in the way", e))?;
            delete(&bus, &target)?;
        }
        hook(Step::Cleared)?;
        let made = channel
            .create(PIN_ID, pin)
            .map_err(|e| fail("keyring to PIN: create", e))?;
        if made != target {
            return Err(fail("keyring to PIN", format!("made {made}, not {target}")));
        }
        hook(Step::Created)?;
        for kept in &before {
            let attributes: HashMap<&str, &str> = kept
                .attributes
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let properties = HashMap::from([
                (
                    "org.freedesktop.Secret.Item.Label",
                    Value::from(kept.label.as_str()),
                ),
                (
                    "org.freedesktop.Secret.Item.Attributes",
                    Value::from(attributes),
                ),
            ]);
            let sealed = channel.seal(&kept.secret, &kept.content_type)?;
            Proxy::new(&bus, NAME, target.as_str(), COLLECTION)
                .and_then(|p| {
                    p.call::<_, _, (OwnedObjectPath, OwnedObjectPath)>(
                        "CreateItem",
                        &(properties, sealed, false),
                    )
                })
                .map_err(|e| fail("keyring to PIN: copy", e))?;
            hook(Step::CopiedOne)?;
        }
        hook(Step::Copied)?;
    }
    let after = items(&bus, &channel, &target)?;
    if after != before {
        if !resuming {
            let _ = delete(&bus, &target);
        }
        return Err(fail(
            "keyring to PIN",
            "the copy does not match; the old keyring stays",
        ));
    }
    say(&format!("keyring to PIN: {} items checked", after.len()));
    hook(Step::Checked)?;
    set_default(&bus, &target)?;
    hook(Step::Defaulted)?;
    delete(&bus, &old).map_err(|e| fail("keyring to PIN: remove the old keyring", e))?;
    hook(Step::Removed)?;
    paths.took_pin().map_err(error)?;
    say("keyring to PIN: done");
    Ok(())
}

/// The keyring's password follows the PIN: from `old` to `new`. Used when
/// the PIN changes (`old` the PIN before) and when it goes (`new` the
/// account password). On failure the keyring keeps `old`.
pub fn change(old: &str, new: &str, to_pin: bool) -> Result<()> {
    let bus = bounded_bus()?;
    let channel = Channel::open(&bus)?;
    let target = default(&bus)?.ok_or("There is no keyring")?;
    channel
        .change(&target, old, new)
        .map_err(|e| fail("keyring password change", e))?;
    let paths = Paths::current().ok_or("No home folder")?;
    if to_pin {
        paths.took_pin()
    } else {
        paths.took_account_password()
    }
    .map_err(error)?;
    say("keyring password change: done");
    Ok(())
}

/// Create keyring where the PIN opens it: `login`, the PIN, the default.
pub fn create_with_pin(pin: &str) -> Result<()> {
    say("keyring create with the PIN: start");
    let bus = bounded_bus()?;
    let channel = Channel::open(&bus)?;
    let made = channel
        .create(PIN_ID, pin)
        .map_err(|e| fail("keyring create with the PIN", e))?;
    set_default(&bus, &made)?;
    Paths::current()
        .ok_or("No home folder")?
        .took_pin()
        .map_err(error)?;
    say("keyring create with the PIN: done");
    Ok(())
}

/// Reset keyring: the default keyring and its saved keys go. The backup,
/// if any, stays: it may be the only way back to the keys.
pub fn reset() -> Result<()> {
    say("keyring reset: start");
    let bus = bounded_bus()?;
    if let Some(d) = default(&bus)? {
        delete(&bus, &d).map_err(|e| fail("keyring reset", e))?;
    }
    Paths::current()
        .ok_or("No home folder")?
        .took_account_password()
        .map_err(error)?;
    say("keyring reset: done");
    Ok(())
}

/// How often a wait for the keyring service looks again.
const POLL: std::time::Duration = std::time::Duration::from_millis(100);

/// The longest a move or a password change may take before it stops, and
/// (a quarter of it) the longest one call to the keyring service may take.
/// A move takes moments; this only ends one that hangs.
pub const LIMIT: std::time::Duration = std::time::Duration::from_secs(40);

/// What a move that went past `LIMIT` stops with.
pub const TIMED_OUT: &str = "the move took too long";

/// The session bus, each call bounded: no call here waits for a person (no
/// prompt), so one that does not answer is a keyring service that hangs.
fn bounded_bus() -> Result<Connection> {
    zbus::blocking::connection::Builder::session()
        .map(|b| b.method_timeout(LIMIT / 4))
        .and_then(|b| b.build())
        .map_err(error)
}

/// Stops the Secret Service daemon when it is gnome-keyring's and ours,
/// and waits for its name to go; the next call starts it again.
fn restart_daemon(bus: &Connection) -> Result<()> {
    let dbus = zbus::blocking::fdo::DBusProxy::new(bus).map_err(error)?;
    let name = zbus::names::BusName::try_from(NAME).map_err(error)?;
    let pid = dbus
        .get_connection_unix_process_id(name.clone())
        .map_err(error)?;
    // Its program, as the kernel names it (Nix wraps it as .gnome-keyring-daemon-wrapped).
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).unwrap_or_default();
    if !exe.to_string_lossy().contains("gnome-keyring-daemon") {
        return Err(fail(
            "keyring restore",
            "the keyring service is not gnome-keyring",
        ));
    }
    // SAFETY: kill sends a signal; the process is the user's own keyring daemon.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    for _ in 0..50 {
        if !dbus.name_has_owner(name.clone()).map_err(error)? {
            return Ok(());
        }
        std::thread::sleep(POLL);
    }
    Err(fail("keyring restore", "the keyring service did not stop"))
}

/// Bring back the copy: the keyring as it was before the move, under the
/// account password, made the default again; the keyring the old PIN
/// opens goes. For a forgotten PIN.
pub fn restore_copy() -> Result<()> {
    say("keyring restore: start");
    let bus = bounded_bus()?;
    let paths = Paths::current().ok_or("No home folder")?;
    let copy = Backup::in_state(paths.state_dir());
    let old = collection_path("Login");
    if !exists(&bus, &old)? {
        let dir = keyrings_dir().ok_or("No data folder")?;
        let file = dir.join("Login.keyring");
        std::fs::copy(copy.file(), &file).map_err(|e| fail("keyring restore: copy", e))?;
        // gnome-keyring reads its folder when it starts, not after: it
        // starts again (D-Bus activation), its keyrings locked.
        restart_daemon(&bus)?;
        let mut tries = 0;
        loop {
            if exists(&bus, &old)? {
                break;
            }
            tries += 1;
            if tries > 30 {
                return Err(fail(
                    "keyring restore",
                    "the keyring service did not load the copy",
                ));
            }
            std::thread::sleep(POLL);
        }
    }
    set_default(&bus, &old)?;
    let target = collection_path(PIN_ID);
    if exists(&bus, &target)? {
        delete(&bus, &target).map_err(|e| fail("keyring restore: remove the PIN keyring", e))?;
    }
    paths.took_account_password().map_err(error)?;
    // The copy is the keyring again: no second one to keep. A copy left
    // with no PIN record would read as a move that stopped.
    copy.discard().map_err(error)?;
    say("keyring restore: done");
    Ok(())
}

#[cfg(test)]
#[path = "to_pin_tests.rs"]
mod tests;
