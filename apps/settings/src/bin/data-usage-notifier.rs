//! Posts Data usage's warning and limit card, as Android's data warning
//! does; divergence itself never notifies. One card, replaced in place: the
//! warning, then "Mobile data off" (only when `LimitReached` says the link
//! went down) or "Limit reached" (data still on), then "Mobile data on"
//! after "Add 1 GB", "Turn on anyway" or data coming back on another way.
//! A tap opens Settings on Data usage. Beside it (`beside`): a card for each
//! app that reached its own limit, and one a day when the day's safe amount
//! is passed. At login it posts the card the state
//! calls for, unless the user cleared that card this cycle. Started at login
//! by data-usage-notifier.service. zbus only: no window, no GPUI.

// Settings' own files, as they are; the notifier uses part of them.
#[allow(dead_code)]
#[path = "../usage/apps.rs"]
mod apps;
#[path = "data-usage-notifier/beside.rs"]
mod beside;
#[allow(dead_code)]
#[path = "../usage/bus.rs"]
mod bus;
#[allow(dead_code)]
#[path = "../usage/day.rs"]
mod day;
/// The installed apps' names and icons.
#[allow(dead_code)]
#[path = "../apps.rs"]
mod desktop;
#[allow(dead_code)]
#[path = "../usage/notes.rs"]
mod notes;
#[allow(dead_code)]
#[path = "../usage/pace.rs"]
mod pace;
#[allow(dead_code)]
#[path = "../usage/policy.rs"]
mod policy;

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use futures_lite::{Stream, StreamExt, future};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MatchRule, MessageStream, proxy};

use beside::Beside;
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
    /// The day's amount was passed.
    DayPassed,
    /// The day's use or amount changed.
    Day,
    /// The app with this id reached its own limit.
    AppLimit(String),
    /// The apps changed while a card of one shows.
    Apps(Vec<apps::App>),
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
    let mut beside = Beside::new(&system);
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
            let day = ["DayUsed", "DayAllowance", "HasDayAllowance"];
            let has = |keys: &[&str]| keys.iter().any(|k| changed.contains_key(*k));
            if has(&relevant) {
                Some(Event::Changed)
            } else {
                has(&day).then_some(Event::Day)
            }
        }))
        .or(divergence(&system, "DayPassed")
            .await?
            .map(|_| Some(Event::DayPassed)))
        .or(beside.limits().await?.map(|app| app.map(Event::AppLimit)))
        .or(beside.changes().await?.map(|apps| apps.map(Event::Apps)))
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

    denial_look::words::load();
    let left = cleared.same_server(&session).await;
    if let Ok(read) = bus::read(&system).await {
        cycle_start = read.cycle.start;
        cleared.span = (read.cycle.start, read.cycle.end);
        shown = at_login(&notifications, &mut cleared, &read.cycle, left.shown).await;
    }
    let span = Some(cleared.span);
    beside
        .at_login(&notifications, &cleared, left.beside, span)
        .await;
    cleared.keep(shown.as_ref().map(|s| s.id), beside.shown());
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
                cleared.span = (read.cycle.start, read.cycle.end);
                beside.follow_day(&notifications, &read).await;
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
            Event::DayPassed => {
                if let Some(read) = read().await {
                    beside.day_passed(&notifications, &read).await;
                }
            }
            Event::Day => {
                if beside.shows_day()
                    && let Some(read) = read().await
                {
                    beside.follow_day(&notifications, &read).await;
                }
            }
            Event::AppLimit(app) => {
                beside
                    .limit_reached(&notifications, &app, Some(cleared.span))
                    .await
            }
            Event::Apps(apps) => beside.follow_apps(&notifications, &apps).await,
            // Denial sends the token just before the action.
            Event::Token(id, value) => token = Some((id, value)),
            Event::Invoked(id, action) => {
                if shown.as_ref().is_none_or(|s| s.id != id) {
                    let token = token.take().filter(|(for_id, _)| *for_id == id);
                    beside
                        .invoked(
                            &notifications,
                            &settings,
                            id,
                            &action,
                            token.map(|(_, t)| t),
                        )
                        .await;
                    cleared.keep(shown.as_ref().map(|s| s.id), beside.shown());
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
                        open_page(&settings, PAGE, token.map(|(_, t)| t)).await;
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
                        cleared.add(old.card.key());
                    }
                } else {
                    beside.closed(id, reason == 2, &mut cleared);
                }
            }
        }
        cleared.keep(shown.as_ref().map(|s| s.id), beside.shown());
    }
    Ok(())
}

/// At login: the card the state calls for, unless cleared this cycle. The
/// card an earlier run left is replaced with it, or closed; only on the same
/// notification server, since ids start over with it.
async fn at_login(
    notifications: &NotificationsProxy<'_>,
    cleared: &mut Cleared,
    cycle: &Cycle,
    left: Option<u32>,
) -> Option<Shown> {
    cleared.cycle(cycle.start);
    let left = left.map(|id| Shown {
        id,
        card: Card::Warning,
    });
    match Card::at_start(cycle.phase).filter(|c| !cleared.has(c.key())) {
        Some(card) => post(notifications, left, card, cycle).await,
        None => {
            if let Some(left) = left {
                close(notifications, left.id).await;
            }
            None
        }
    }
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
    let mut actions = vec![("default", denial_look::words::tr("See usage"))];
    actions.extend(
        note.actions
            .iter()
            .map(|(key, label)| (*key, denial_look::words::tr(label))),
    );
    let replaces = old.as_ref().map(|s| s.id);
    let sent = send(
        notifications,
        replaces,
        note.icon,
        &note.summary,
        &note.body,
        &actions,
        false,
    );
    sent.await.map(|id| Shown { id, card }).or(old)
}

/// Shows a card in place of `old`, or as a new one: its id. `actions` are
/// keys and labels. `quiet`: it changes in place and alerts nobody.
#[allow(clippy::too_many_arguments)]
async fn send(
    notifications: &NotificationsProxy<'_>,
    old: Option<u32>,
    icon: &str,
    summary: &str,
    body: &str,
    actions: &[(&str, &str)],
    quiet: bool,
) -> Option<u32> {
    let actions: Vec<&str> = actions
        .iter()
        .flat_map(|&(key, label)| [key, label])
        .collect();
    let mut hints = HashMap::from([
        ("desktop-entry", Value::from(APP)),
        ("category", Value::from("network")),
        // The card stays after an action, to be replaced with what it did.
        ("resident", Value::from(true)),
    ]);
    if quiet {
        // Denial alerts again when a card's words change, unless told not to.
        hints.insert("x-denial-alert", Value::from(false));
    }
    notifications
        .notify(
            "Settings",
            old.unwrap_or(0),
            icon,
            summary,
            body,
            &actions,
            hints,
            -1,
        )
        .await
        .inspect_err(|error| eprintln!("data-usage-notifier: notifying: {error}"))
        .ok()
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

/// Settings on `page`: the running one, or a new one. Either way the
/// activation token raises the window.
async fn open_page(settings: &SettingsProxy<'_>, page: &str, token: Option<String>) {
    let token = token.unwrap_or_default();
    match settings.open(page, &token).await {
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
    command.arg(page);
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
    /// The cards on show, and the server they are on (`server`).
    left: Left,
    server: String,
    /// The open cycle's first moment and the next one's; not saved.
    span: (i64, i64),
}

/// The ids of the cards on show: the warning's or limit's, and those beside
/// it by their app's id.
#[derive(Clone, Default, PartialEq)]
struct Left {
    shown: Option<u32>,
    beside: HashMap<String, u32>,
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
            left: Left {
                shown: kept["shown"].as_u64().and_then(|id| u32::try_from(id).ok()),
                beside: serde_json::from_value(kept["beside"].clone()).unwrap_or_default(),
            },
            span: (0, 0),
            path,
        }
    }

    /// Takes the notification server running now, and the cards an earlier
    /// run left on it. Ids start over with the server, so those of another
    /// one say nothing.
    async fn same_server(&mut self, session: &Connection) -> Left {
        let server = server(session).await;
        let left = std::mem::take(&mut self.left);
        let same = !server.is_empty() && self.server == server;
        self.server = server;
        if same { left } else { Left::default() }
    }

    /// Notes the cards on show.
    fn keep(&mut self, shown: Option<u32>, beside: HashMap<String, u32>) {
        let left = Left { shown, beside };
        if self.left != left {
            self.left = left;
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

    fn has(&self, card: &str) -> bool {
        self.cards.iter().any(|c| c == card)
    }

    fn add(&mut self, card: &str) {
        if !self.has(card) {
            self.cards.push(card.to_owned());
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
            "shown": self.left.shown,
            "beside": self.left.beside,
            "server": self.server,
        });
        let _ = std::fs::write(path, kept.to_string());
    }
}
