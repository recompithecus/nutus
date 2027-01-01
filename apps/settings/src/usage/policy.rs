//! The service that counts mobile data by app and stops apps: Data Saver,
//! and what each app may use. Its names stand here and nowhere else.
//! src/bin/data-usage-notifier.rs takes this file as it is beside `apps.rs`.
//!
//! The setters need the service's polkit action, which the active session's
//! user has.

use std::time::Duration;

use async_channel::Sender;
use futures_lite::{FutureExt, StreamExt};
use zbus::fdo::DBusProxy;
use zbus::{Connection, MatchRule, MessageStream};

use super::apps::{App, Background, State};

const NAME: &str = "org.netgate";
const PATH: &str = "/org/netgate";
const POLICY: &str = "org.netgate.Policy1";
/// The signal for an app that just reached its limit; it carries its id.
#[allow(dead_code, reason = "the notifier's")]
pub const LIMIT_REACHED: &str = "LimitReached";

/// A burst of changes is read once, this long after the first.
const SETTLE: Duration = Duration::from_millis(150);
const RETRY: Duration = Duration::from_secs(2);

/// What the service reports now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub saver: bool,
    pub apps: Vec<App>,
}

/// The way to the service.
#[derive(Clone)]
pub struct Link {
    bus: Connection,
}

impl Link {
    pub fn new(bus: Connection) -> Self {
        Self { bus }
    }

    async fn call<B>(&self, method: &str, body: &B) -> zbus::Result<zbus::Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        self.bus
            .call_method(Some(NAME), PATH, Some(POLICY), method, body)
            .await
    }

    pub async fn set_saver(&self, on: bool) -> zbus::Result<()> {
        self.call("SetDataSaver", &(on,)).await.map(drop)
    }

    /// Sends what may be set of `app`: mobile data, background, limit.
    pub async fn set_app(&self, app: &App) -> zbus::Result<()> {
        let body = (
            app.id.as_str(),
            app.mobile,
            app.background.wire(),
            app.limit,
        );
        self.call("SetApp", &body).await.map(drop)
    }

    /// No limit for the app until the cycle ends; the limit stays set.
    #[allow(dead_code, reason = "the notifier's")]
    pub async fn lift_limit(&self, id: &str) -> zbus::Result<()> {
        self.call("OverrideApp", &(id,)).await.map(drop)
    }

    pub async fn apps(&self) -> zbus::Result<Vec<App>> {
        type Row = (String, bool, u8, u64, u64, u64, u8);
        let rows: Vec<Row> = self.call("ListApps", &()).await?.body().deserialize()?;
        Ok(rows
            .into_iter()
            .map(|(id, mobile, background, limit, front, back, state)| App {
                id,
                mobile,
                background: Background::parse(background),
                limit,
                front,
                back,
                state: State::parse(state),
            })
            .collect())
    }

    pub async fn read(&self) -> zbus::Result<Policy> {
        let saver = self
            .bus
            .call_method(
                Some(NAME),
                PATH,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &(POLICY, "DataSaver"),
            )
            .await?
            .body()
            .deserialize::<zbus::zvariant::OwnedValue>()?
            .try_into()?;
        Ok(Policy {
            saver,
            apps: self.apps().await?,
        })
    }

    /// The service's signals: all of them, or those named `member`.
    pub async fn signals(&self, member: Option<&'static str>) -> zbus::Result<MessageStream> {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender(NAME)?
            .path(PATH)?;
        let rule = match member {
            Some(member) => rule.member(member)?,
            None => rule,
        };
        MessageStream::for_match_rule(rule.build(), &self.bus, Some(64)).await
    }
}

/// Drops what `signals` holds already. Listing the apps makes the service
/// count, and signal what it counted before it answers: what came before
/// the answer is in the answer, and reading again for it would never end.
pub async fn drain(signals: &mut MessageStream) {
    while let Some(Some(_)) = futures_lite::future::poll_once(signals.next()).await {}
}

/// Follows the service for as long as `updates` is heard: what it reports,
/// or None while it does not run.
pub async fn follow(updates: Sender<Option<(Link, Policy)>>) {
    loop {
        if let Err(error) = follow_service(&updates).await {
            if updates.is_closed() {
                return;
            }
            eprintln!("settings: following {NAME}: {error}");
            let _ = updates.send(None).await;
            async_io::Timer::after(RETRY).await;
        }
    }
}

/// Follows the service until it starts or stops.
async fn follow_service(updates: &Sender<Option<(Link, Policy)>>) -> zbus::Result<()> {
    let send = |update| async move {
        updates
            .send(update)
            .await
            .map_err(|_| zbus::Error::Failure("the window is gone".into()))
    };
    let bus = Connection::system().await?;
    let dbus = DBusProxy::new(&bus).await?;
    let mut owners = dbus
        .receive_name_owner_changed_with_args(&[(0, NAME)])
        .await?;
    if !dbus.name_has_owner(NAME.try_into()?).await? {
        send(None).await?;
        owners.next().await;
        return Ok(());
    }
    let link = Link::new(bus);
    let mut signals = link.signals(None).await?;
    loop {
        let policy = link.read().await?;
        drain(&mut signals).await;
        send(Some((link.clone(), policy))).await?;
        let changed = async { signals.next().await.is_some() }
            .or(async { owners.next().await.map(|_| false).unwrap_or(false) })
            .await;
        if !changed {
            return Ok(());
        }
        async_io::Timer::after(SETTLE).await;
        drain(&mut signals).await;
    }
}

/// Changes one app and lifts its limit on the service of the bus, a fake
/// one: `cargo test -- --ignored talks_to_the_service`.
#[cfg(test)]
#[test]
#[ignore = "needs a fake service on the system bus, whose app is at its limit"]
fn talks_to_the_service() {
    futures_lite::future::block_on(async {
        let link = Link::new(Connection::system().await.unwrap());
        let mut app = link
            .apps()
            .await
            .unwrap()
            .into_iter()
            .find(|app| app.state == State::Limit)
            .unwrap();
        link.lift_limit(&app.id).await.unwrap();
        app.background = Background::Never;
        link.set_app(&app).await.unwrap();
        link.set_saver(false).await.unwrap();
        let now = link.read().await.unwrap();
        assert!(!now.saver);
        let now = now.apps.into_iter().find(|each| each.id == app.id).unwrap();
        assert!(now.lifted());
        assert_eq!(now.background, Background::Never);
    });
}
