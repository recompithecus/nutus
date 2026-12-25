//! The prompter on the session bus: the name `org.gnome.keyring.SystemPrompter`,
//! the object gcr's callers expect, and the calls back to them. Bus calls
//! wait for the prompter's answer; calls back go out in order from a thread
//! of their own, so a caller that answers slowly never stalls the bus.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::fdo::{self, RequestNameFlags, RequestNameReply};
use zbus::message::Header;
use zbus::zvariant::{ObjectPath, OwnedValue};
use zeroize::Zeroizing;

use super::{Caller, Card, Command, Effects, Prompter, pam};
use crate::agent::ui;

const NAME: &str = "org.gnome.keyring.SystemPrompter";
const PATH: &str = "/org/gnome/keyring/Prompter";
const CALLBACK: &str = "org.gnome.keyring.internal.Prompter.Callback";
/// How long the first PromptReady waits for BeginPrompting's return.
const BEGIN_SETTLE: Duration = Duration::from_millis(40);

/// The keyring card: this program with `--keyring`.
pub const DIALOG: ui::Dialog = ui::Dialog {
    flag: "--keyring",
    socket: "DENIAL_KEYRING_SOCKET",
    token: "DENIAL_KEYRING_TOKEN",
};

pub(super) type Answer = SyncSender<Result<(), String>>;
pub(super) type Inbox = Sender<(Command, Option<Answer>)>;

struct Service {
    inbox: Inbox,
}

impl Service {
    fn ask(&self, command: Command) -> fdo::Result<()> {
        let (answer, answered) = mpsc::sync_channel(1);
        self.inbox
            .send((command, Some(answer)))
            .map_err(|_| fdo::Error::Failed("The prompter stopped".into()))?;
        answered
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| fdo::Error::Failed("The prompter did not answer".into()))?
            .map_err(fdo::Error::Failed)
    }
}

fn caller(header: &Header<'_>, callback: &ObjectPath<'_>) -> fdo::Result<Caller> {
    let name = header
        .sender()
        .ok_or_else(|| fdo::Error::Failed("No sender".into()))?;
    Ok(Caller {
        name: name.to_string(),
        path: callback.to_string(),
    })
}

#[zbus::interface(name = "org.gnome.keyring.internal.Prompter")]
impl Service {
    fn begin_prompting(
        &self,
        #[zbus(header)] header: Header<'_>,
        callback: ObjectPath<'_>,
    ) -> fdo::Result<()> {
        self.ask(Command::Begin(caller(&header, &callback)?))
    }

    fn perform_prompt(
        &self,
        #[zbus(header)] header: Header<'_>,
        callback: ObjectPath<'_>,
        kind: &str,
        properties: HashMap<String, OwnedValue>,
        exchange: &str,
    ) -> fdo::Result<()> {
        self.ask(Command::Perform {
            caller: caller(&header, &callback)?,
            kind: kind.to_owned(),
            changed: properties,
            exchange: exchange.to_owned(),
        })
    }

    fn stop_prompting(
        &self,
        #[zbus(header)] header: Header<'_>,
        callback: ObjectPath<'_>,
    ) -> fdo::Result<()> {
        self.ask(Command::Stop(caller(&header, &callback)?))
    }
}

pub(super) enum Out {
    Ready(Caller, String, HashMap<String, OwnedValue>, String),
    Done(Caller),
}

struct Bus {
    config: ui::Config,
    inbox: Inbox,
    out: Sender<Out>,
}

impl Effects for Bus {
    fn ready(
        &mut self,
        caller: &Caller,
        reply: &str,
        props: HashMap<String, OwnedValue>,
        exchange: String,
    ) {
        let _ = self.out.send(Out::Ready(
            caller.clone(),
            reply.to_owned(),
            props,
            exchange,
        ));
    }

    fn done(&mut self, caller: &Caller) {
        let _ = self.out.send(Out::Done(caller.clone()));
    }

    fn show(&mut self, id: u64) -> Result<Box<dyn Card>, String> {
        let inbox = self.inbox.clone();
        let card = ui::Ui::start(&self.config, DIALOG, move |input| {
            let command = match input {
                Some(input) => Command::Ui(id, input),
                None => Command::UiClosed(id),
            };
            inbox.send((command, None)).is_ok()
        })?;
        Ok(Box::new(card))
    }

    fn check(&mut self, id: u64, password: Zeroizing<String>) {
        let inbox = self.inbox.clone();
        std::thread::spawn(move || {
            let ok = user().is_some_and(|user| pam::check(&user, &password));
            let _ = inbox.send((Command::Checked(id, ok, password), None));
        });
    }
}

/// Serves the prompter until the session bus goes. Another prompter that
/// owns the name keeps it: this one says so and stops.
pub fn run(config: ui::Config) -> Result<(), String> {
    serve_bus(|inbox, out| Bus { config, inbox, out })
}

/// Owns the name and serves the prompter `make` builds from the inbox
/// and the calls back, until the bus goes.
pub(super) fn serve_bus<E: Effects>(
    make: impl FnOnce(Inbox, Sender<Out>) -> E,
) -> Result<(), String> {
    let connection = Connection::session().map_err(|e| e.to_string())?;
    let (inbox, commands) = mpsc::channel();
    connection
        .object_server()
        .at(
            PATH,
            Service {
                inbox: inbox.clone(),
            },
        )
        .map_err(|e| e.to_string())?;
    let owned = connection
        .request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into())
        .map_err(|e| e.to_string())?;
    if owned != RequestNameReply::PrimaryOwner {
        eprintln!(
            "denial-polkit-agent: another keyring prompter owns {NAME}; leaving it in charge"
        );
        return Ok(());
    }
    eprintln!("denial-polkit-agent: answering the keyring's prompts");
    let (out, outgoing) = mpsc::channel();
    let calls = connection.clone();
    std::thread::spawn(move || call_back(&calls, outgoing));
    let watcher = inbox.clone();
    let proxy = zbus::blocking::fdo::DBusProxy::new(&connection).map_err(|e| e.to_string())?;
    let changes = proxy
        .receive_name_owner_changed()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        for change in changes {
            let Ok(args) = change.args() else { continue };
            if args.new_owner().is_none()
                && args.name().starts_with(':')
                && watcher
                    .send((Command::Vanished(args.name().to_string()), None))
                    .is_err()
            {
                break;
            }
        }
    });
    // The keyring opening, by a prompt or by the PIN at the lock screen.
    let opened = connection.clone();
    std::thread::spawn(move || watch_opening(&opened));
    let declined = denial_keyring::declined::path();
    let mut prompter = Prompter::new(make(inbox, out), declined);
    serve(&mut prompter, &commands);
    Ok(())
}

fn serve<E: Effects>(prompter: &mut Prompter<E>, commands: &Receiver<(Command, Option<Answer>)>) {
    for (command, answer) in commands {
        let result = prompter.command(command);
        if let Some(answer) = answer {
            let _ = answer.send(result);
        }
    }
}

fn call_back(connection: &Connection, outgoing: Receiver<Out>) {
    for message in outgoing {
        if matches!(&message, Out::Ready(_, reply, _, _) if reply.is_empty()) {
            // The first PromptReady answers BeginPrompting, whose method
            // return zbus sends from another thread once the handler is
            // done. Arriving first, it is dropped by gcr's caller (seen
            // with gnome-keyring 50): give the return time to go out.
            std::thread::sleep(BEGIN_SETTLE);
        }
        // Sent without waiting for a reply, in order: a caller that is slow
        // to answer, or never answers PromptDone, never holds the next
        // caller's PromptReady back.
        let result = match &message {
            Out::Ready(caller, reply, props, exchange) => send(
                connection,
                caller,
                "PromptReady",
                &(reply.as_str(), props, exchange.as_str()),
            ),
            Out::Done(caller) => send(connection, caller, "PromptDone", &()),
        };
        if let Err(error) = result {
            eprintln!("denial-polkit-agent: keyring callback failed: {error}");
        }
    }
}

/// Prunes the keyring's old copy now and at each change of a keyring
/// (gnome-keyring says CollectionChanged when one locks or opens).
fn watch_opening(connection: &Connection) {
    prune_backup(connection);
    // No property cache: a match rule only, so this starts no daemon.
    let Ok(service) = zbus::blocking::proxy::Builder::<zbus::blocking::Proxy>::new(connection)
        .destination("org.freedesktop.secrets")
        .and_then(|b| b.path("/org/freedesktop/secrets"))
        .and_then(|b| b.interface("org.freedesktop.Secret.Service"))
        .map(|b| b.cache_properties(zbus::proxy::CacheProperties::No))
        .and_then(|b| b.build())
    else {
        return;
    };
    let Ok(changes) = service.receive_signal("CollectionChanged") else {
        return;
    };
    for _ in changes {
        prune_backup(connection);
    }
}

/// The copy Settings kept of the keyring before the move to the PIN goes
/// once the PIN opened the keyring in a later boot
/// (`denial_keyring::backup`).
fn prune_backup(connection: &Connection) {
    use denial_keyring::{backup, rule};
    let Some(paths) = rule::Paths::current() else {
        return;
    };
    let copy = backup::Backup::in_state(paths.state_dir());
    if !copy.exists() || paths.keyring() != rule::Keyring::Pin {
        return;
    }
    let open = zbus::blocking::Proxy::new(
        connection,
        "org.freedesktop.secrets",
        "/org/freedesktop/secrets/aliases/default",
        "org.freedesktop.Secret.Collection",
    )
    .and_then(|collection| collection.get_property::<bool>("Locked"))
    .is_ok_and(|locked| !locked);
    match copy.prune(&backup::boot_id().unwrap_or_default(), open) {
        Ok(true) => eprintln!(
            "denial-polkit-agent: the PIN opened the keyring after a restart; its old copy is deleted"
        ),
        Ok(false) => {}
        Err(error) => eprintln!("denial-polkit-agent: deleting the keyring's old copy: {error}"),
    }
}

/// This process's user's name, from the password database.
fn user() -> Option<String> {
    let mut buffer = vec![0 as libc::c_char; 4096];
    // SAFETY: passwd is plain data, filled by getpwuid_r.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found = std::ptr::null_mut();
    // SAFETY: every pointer is live and the buffer's length is its own.
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entry,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut found,
        )
    };
    if status != 0 || found.is_null() {
        return None;
    }
    // SAFETY: getpwuid_r set pw_name to a NUL-terminated string in buffer.
    let name = unsafe { std::ffi::CStr::from_ptr(entry.pw_name) };
    name.to_str().ok().map(str::to_owned)
}

/// Calls `member` on the caller's callback, expecting no reply.
fn send<B>(connection: &Connection, caller: &Caller, member: &str, body: &B) -> zbus::Result<()>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let message = zbus::Message::method_call(caller.path.as_str(), member)?
        .destination(caller.name.as_str())?
        .interface(CALLBACK)?
        .with_flags(zbus::message::Flags::NoReplyExpected)?
        .build(body)?;
    connection.send(&message)
}
