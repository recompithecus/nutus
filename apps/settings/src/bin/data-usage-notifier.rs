//! Posts Data usage's warning and limit card, as Android's data warning
//! does; divergence itself never notifies. One card, replaced in place: the
//! warning, then "Mobile data off" (only when `LimitReached` says the link
//! went down) or "Limit reached" (data still on), then "Mobile data on"
//! after "Add 1 GB", "Turn on anyway" or data coming back on another way.
//! A tap opens Settings on Data usage. At login it posts the card the state
//! calls for, unless the user cleared that card this cycle. Started at login
//! by data-usage-notifier.service. zbus only: no window, no GPUI.

// Settings' own files, as they are; the notifier uses part of them.
#[allow(dead_code)]
#[path = "../usage/bus.rs"]
mod bus;
#[allow(dead_code)]
#[path = "../usage/notes.rs"]
mod notes;
#[allow(dead_code)]
#[path = "../usage/pace.rs"]
mod pace;

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use futures_lite::{Stream, StreamExt, future};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MatchRule, MessageStream, proxy};

use notes::{Card, Follow};
use pace::{Cycle, GB};

/// Settings' page for the card's tap.
const PAGE: &str = "data-usage";
const APP: &str = "org.denialwm.Settings";

#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    fn close_notification(&self, id: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn activation_token(&self, id: u32, activation_token: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.denialwm.Settings1",
    default_service = "org.denialwm.Settings",
    default_path = "/org/denialwm/Settings"
)]
trait Settings {
    fn open(&self, page: &str, activation_token: &str) -> zbus::Result<()>;
}

enum Event {
    Warning,
    Limit {
        cut: bool,
    },
    /// State, the limit or the cycle changed.
    Changed,
    Invoked(u32, String),
    Token(u32, String),
    Closed(u32, u32),
}

/// The card on show.
struct Shown {
    id: u32,
    card: Card,
}

fn main() -> ExitCode {
    match future::block_on(run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("data-usage-notifier: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> zbus::Result<()> {
    let system = Connection::system().await?;
    let session = Connection::session().await?;
    let notifications = NotificationsProxy::new(&session).await?;
    let settings = SettingsProxy::new(&session).await?;
    let events = divergence(&system, "WarningReached")
        .await?
        .map(|_| Some(Event::Warning))
        .or(divergence(&system, "LimitReached").await?.map(|m| {
            let (_, cut): (u64, bool) = m.ok()?.body().deserialize().ok()?;
            Some(Event::Limit { cut })
        }))
        .or(properties(&system).await?.map(|m| {
            let message = m.ok()?;
            let (_, changed, _): (String, HashMap<String, OwnedValue>, Vec<String>) =
                message.body().deserialize().ok()?;
            let relevant = ["State", "CycleStart", "LimitBytes", "WarningBytes"];
            Some(if relevant.iter().any(|k| changed.contains_key(*k)) {
                Event::Changed
            } else {
                return None;
            })
        }))
        .or(notifications.receive_action_invoked().await?.map(|s| {
            let args = s.args().ok()?;
            Some(Event::Invoked(*args.id(), args.action_key().clone()))
        }))
        .or(notifications.receive_activation_token().await?.map(|s| {
            let args = s.args().ok()?;
            Some(Event::Token(*args.id(), args.activation_token().clone()))
        }))
        .or(notifications.receive_notification_closed().await?.map(|s| {
            let args = s.args().ok()?;
            Some(Event::Closed(*args.id(), *args.reason()))
        }));
    let mut events = Box::pin(events);
    let mut cleared = Cleared::load();
    let mut shown: Option<Shown> = None;
    let mut cycle_start = 0;
    let mut token: Option<(u32, String)> = None;

    if let Ok(read) = bus::read(&system).await {
        cycle_start = read.cycle.start;
        shown = at_login(&session, &notifications, &mut cleared, &read.cycle).await;
    }
    while let Some(event) = events.next().await {
        let Some(event) = event else { continue };
        let read = || async { bus::read(&system).await.ok() };
        match event {
            Event::Warning | Event::Limit { .. } => {
                let card = match event {
                    Event::Limit { cut: true } => Card::Cut,
                    Event::Limit { cut: false } => Card::Still,
                    _ => Card::Warning,
                };
                if let Some(read) = read().await {
                    shown = post(&notifications, shown.take(), card, &read.cycle).await;
                }
            }
            Event::Changed => {
                let Some(read) = read().await else { continue };
                if read.cycle.start != cycle_start {
                    // A new cycle: what was said is over.
                    cycle_start = read.cycle.start;
                    cleared.cycle(cycle_start);
                    if let Some(old) = shown.take() {
                        close(&notifications, old.id).await;
                    }
                    continue;
                }
                let Some(card) = shown.as_ref().map(|s| s.card) else {
                    continue;
                };
                match notes::follow(card, read.cycle.phase, read.cycle.limit) {
                    Follow::Keep => {}
                    Follow::Close => {
                        if let Some(old) = shown.take() {
                            close(&notifications, old.id).await;
                        }
                    }
                    Follow::Become(next) => {
                        shown = post(&notifications, shown.take(), next, &read.cycle).await;
                    }
                }
            }
            // Denial sends the token just before the action.
            Event::Token(id, value) => token = Some((id, value)),
            Event::Invoked(id, action) => {
                if shown.as_ref().is_none_or(|s| s.id != id) {
                    continue;
                }
                let next = match action.as_str() {
                    "add" => act(&system, "AddToLimit", &(GB,))
                        .await
                        .then_some(Card::Added),
                    "anyway" => act(&system, "OverrideCycle", &())
                        .await
                        .then_some(Card::Anyway),
                    "off" => {
                        mobile_data_off(&system).await;
                        if let Some(old) = shown.take() {
                            close(&notifications, old.id).await;
                        }
                        None
                    }
                    "default" | "usage" => {
                        let token = token.take().filter(|(for_id, _)| *for_id == id);
                        open_usage(&settings, token.map(|(_, t)| t)).await;
                        if let Some(old) = shown.take() {
                            close(&notifications, old.id).await;
                        }
                        None
                    }
                    _ => None,
                };
                if let (Some(next), Some(read)) = (next, read().await) {
                    shown = post(&notifications, shown.take(), next, &read.cycle).await;
                }
            }
            Event::Closed(id, reason) => {
                if let Some(old) = shown.take_if(|s| s.id == id) {
                    // 2: the user cleared it.
                    if reason == 2 {
                        cleared.add(old.card);
                    }
                }
            }
        }
        cleared.keep(shown.as_ref().map(|s| s.id));
    }
    Ok(())
}

/// At login: the card the state calls for, unless cleared this cycle. The
/// card an earlier run left is replaced with it, or closed; only on the same
/// notification server, since ids start over with it.
async fn at_login(
    session: &Connection,
    notifications: &NotificationsProxy<'_>,
    cleared: &mut Cleared,
    cycle: &Cycle,
) -> Option<Shown> {
    cleared.cycle(cycle.start);
    let server = server(session).await;
    let left = (!server.is_empty() && cleared.server == server)
        .then_some(cleared.shown)
        .flatten()
        .map(|id| Shown {
            id,
            card: Card::Warning,
        });
    cleared.server = server;
    let shown = match Card::at_start(cycle.phase).filter(|&c| !cleared.has(c)) {
        Some(card) => post(notifications, left, card, cycle).await,
        None => {
            if let Some(left) = left {
                close(notifications, left.id).await;
            }
            None
        }
    };
    cleared.keep(shown.as_ref().map(|s| s.id));
    shown
}

/// One of divergence's signals.
async fn divergence(bus: &Connection, member: &'static str) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(bus::NAME)?
        .path(bus::PATH)?
        .interface(bus::USAGE)?
        .member(member)?
        .build();
    MessageStream::for_match_rule(rule, bus, Some(16)).await
}

/// Usage1's property changes.
async fn properties(
    bus: &Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<zbus::Message>>> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(bus::NAME)?
        .path(bus::PATH)?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .arg(0, bus::USAGE)?
        .build();
    MessageStream::for_match_rule(rule, bus, Some(64)).await
}

/// Shows `card` in place of `old`, or as a new card.
async fn post(
    notifications: &NotificationsProxy<'_>,
    old: Option<Shown>,
    card: Card,
    cycle: &Cycle,
) -> Option<Shown> {
    denial_look::words::load();
    let note = notes::note(card, cycle, now());
    let mut actions: Vec<&str> = vec!["default", denial_look::words::tr("See usage")];
    for (key, label) in &note.actions {
        actions.push(key);
        actions.push(denial_look::words::tr(label));
    }
    let hints = HashMap::from([
        ("desktop-entry", Value::from(APP)),
        ("category", Value::from("network")),
        // The card stays after an action, to be replaced with what it did.
        ("resident", Value::from(true)),
    ]);
    let replaces = old.as_ref().map_or(0, |s| s.id);
    match notifications
        .notify(
            "Settings",
            replaces,
            note.icon,
            &note.summary,
            &note.body,
            &actions,
            hints,
            -1,
        )
        .await
    {
        Ok(id) => Some(Shown { id, card }),
        Err(error) => {
            eprintln!("data-usage-notifier: notifying: {error}");
            old
        }
    }
}

async fn close(notifications: &NotificationsProxy<'_>, id: u32) {
    if let Err(error) = notifications.close_notification(id).await {
        eprintln!("data-usage-notifier: closing: {error}");
    }
}

/// Calls divergence; true when it did it.
async fn act<B>(bus: &Connection, method: &str, body: &B) -> bool
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    match bus::call(bus, method, body).await {
        Ok(()) => true,
        Err(error) => {
            eprintln!("data-usage-notifier: {method}: {error}");
            false
        }
    }
}

/// "Turn off": mobile data off through dmail, as the shade's tile does.
async fn mobile_data_off(bus: &Connection) {
    let off = bus
        .call_method(
            Some("org.dmail"),
            "/org/dmail",
            Some("org.dmail.Data1"),
            "SetEnabled",
            &(false,),
        )
        .await;
    if let Err(error) = off {
        eprintln!("data-usage-notifier: turning mobile data off: {error}");
    }
}

/// Settings on Data usage: the running one, or a new one. Either way the
/// activation token raises the window.
async fn open_usage(settings: &SettingsProxy<'_>, token: Option<String>) {
    let token = token.unwrap_or_default();
    match settings.open(PAGE, &token).await {
        Ok(()) => return,
        Err(zbus::Error::MethodError(name, ..))
            if name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown" => {}
        Err(error) => return eprintln!("data-usage-notifier: opening Settings: {error}"),
    }
    let beside = std::env::current_exe().ok().and_then(|exe| {
        ["denial-settings", "settings"]
            .iter()
            .map(|name| exe.with_file_name(name))
            .find(|path| path.exists())
    });
    let program = beside.unwrap_or_else(|| PathBuf::from("denial-settings"));
    let mut command = Command::new(&program);
    command.arg(PAGE);
    if !token.is_empty() {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    match command.spawn() {
        // Reaped on its own thread so it never lingers as a zombie.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => eprintln!("data-usage-notifier: {}: {error}", program.display()),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The notification server running now: this boot, and its process.
async fn server(session: &Connection) -> String {
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
    let Ok(dbus) = zbus::fdo::DBusProxy::new(session).await else {
        return String::new();
    };
    let Ok(name) = zbus::names::BusName::try_from("org.freedesktop.Notifications") else {
        return String::new();
    };
    match dbus.get_connection_unix_process_id(name).await {
        Ok(pid) => format!("{}:{pid}", boot.trim()),
        Err(_) => String::new(),
    }
}

/// The cards the user cleared this cycle, which login does not post again,
/// and the card on show, so the next run replaces or closes it:
/// `$XDG_STATE_HOME/denial/data-usage-notifier.json`.
#[derive(Default)]
struct Cleared {
    path: Option<PathBuf>,
    cycle: i64,
    cards: Vec<String>,
    /// The id of the card on show, and the server it is on (`server`).
    shown: Option<u32>,
    server: String,
}

impl Cleared {
    fn load() -> Self {
        let path = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .map(|dir| dir.join("denial/data-usage-notifier.json"));
        let kept: serde_json::Value = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            cycle: kept["cycle"].as_i64().unwrap_or(0),
            cards: kept["cleared"]
                .as_array()
                .map(|cards| {
                    cards
                        .iter()
                        .filter_map(|c| c.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            server: kept["server"].as_str().unwrap_or("").to_owned(),
            shown: kept["shown"].as_u64().and_then(|id| u32::try_from(id).ok()),
            path,
        }
    }

    /// Notes the card on show.
    fn keep(&mut self, shown: Option<u32>) {
        if self.shown != shown {
            self.shown = shown;
            self.save();
        }
    }

    /// Forgets what was cleared in another cycle.
    fn cycle(&mut self, start: i64) {
        if self.cycle != start {
            self.cycle = start;
            self.cards.clear();
            self.save();
        }
    }

    fn has(&self, card: Card) -> bool {
        self.cards.iter().any(|c| c == card.key())
    }

    fn add(&mut self, card: Card) {
        if !self.has(card) {
            self.cards.push(card.key().to_owned());
            self.save();
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let kept = serde_json::json!({
            "cycle": self.cycle,
            "cleared": self.cards,
            "shown": self.shown,
            "server": self.server,
        });
        let _ = std::fs::write(path, kept.to_string());
    }
}
