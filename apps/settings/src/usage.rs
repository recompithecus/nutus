//! Mobile data usage through divergence, Phonewave's count per SIM and
//! billing cycle (`org.divergence.Usage1` on the system bus,
//! phonewave/services/modem/divergence/src/bus.rs). Read whole at start and
//! again after every change it signals; what the user sets goes to it
//! through a `Link`. A setter needs polkit's `org.divergence.configure`,
//! which the active session's user has.

pub mod apps;
pub mod bus;
pub mod day;
#[cfg(test)]
mod notes;
pub mod pace;
pub mod policy;
pub mod sims;

use std::time::Duration;

use async_channel::Sender;
use futures_lite::{FutureExt, StreamExt};
use zbus::fdo::DBusProxy;
use zbus::{Connection, MatchRule, MessageStream};

use bus::{NAME, PATH, USAGE};
pub use pace::Cycle;

/// A burst of changes is read once, this long after the first.
const SETTLE: Duration = Duration::from_millis(150);
const RETRY: Duration = Duration::from_secs(2);
/// Earlier cycles the page lists.
pub const EARLIER: usize = 3;

/// One cycle, ended or open: its dates and total.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub start: i64,
    pub end: i64,
    pub total: u64,
}

/// What divergence reports now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// The SIM counted: dmail's SIM id; empty while none is known.
    pub sim: String,
    /// The day of the month cycles start on, 1-31.
    pub cycle_day: u8,
    pub cycle: Cycle,
    pub day: day::Day,
    /// The SIM's ended cycles, newest first, `EARLIER` at most.
    pub earlier: Vec<Past>,
}

/// Why divergence said no.
#[derive(Debug)]
pub struct Refusal(pub String);

impl From<zbus::Error> for Refusal {
    fn from(error: zbus::Error) -> Self {
        match error {
            zbus::Error::MethodError(name, said, _) => {
                Refusal(said.unwrap_or_else(|| name.to_string()))
            }
            error => Refusal(error.to_string()),
        }
    }
}

/// The way to divergence.
#[derive(Clone)]
pub struct Link {
    bus: Connection,
}

impl Link {
    async fn call<B>(&self, method: &str, body: &B) -> Result<(), Refusal>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        Ok(bus::call(&self.bus, method, body).await?)
    }

    /// Saved for the SIM in use; the open cycle ends at the new day.
    pub async fn set_cycle_day(&self, day: u8) -> Result<(), Refusal> {
        self.call("SetCycleDay", &(day,)).await
    }

    /// 0 for none.
    pub async fn set_warning(&self, bytes: u64) -> Result<(), Refusal> {
        self.call("SetWarningBytes", &(bytes,)).await
    }

    /// 0 for none. A limit above the total turns data back on if the limit
    /// had turned it off.
    pub async fn set_limit(&self, bytes: u64) -> Result<(), Refusal> {
        self.call("SetLimitBytes", &(bytes,)).await
    }

    /// This cycle's total becomes the carrier's figure.
    pub async fn correct(&self, bytes: u64) -> Result<(), Refusal> {
        self.call("CorrectUsed", &(bytes,)).await
    }

    /// "Add 1 GB": the limit `bytes` above the total, data back on.
    pub async fn add_to_limit(&self, bytes: u64) -> Result<(), Refusal> {
        self.call("AddToLimit", &(bytes,)).await
    }

    /// "Turn on anyway": no limit until the cycle ends.
    pub async fn override_cycle(&self) -> Result<(), Refusal> {
        self.call("OverrideCycle", &()).await
    }

    /// A SIM's cycles, newest first, the open one included.
    pub async fn cycles(&self, sim: &str) -> zbus::Result<Vec<Past>> {
        let rows: Vec<(i64, i64, u64, u64, u64)> = self
            .bus
            .call_method(Some(NAME), PATH, Some(USAGE), "ListCycles", &(sim, 0u32))
            .await?
            .body()
            .deserialize()?;
        Ok(rows
            .into_iter()
            .map(|(start, end, _, _, total)| Past { start, end, total })
            .collect())
    }

    async fn read(&self) -> zbus::Result<Usage> {
        let read = bus::read(&self.bus).await?;
        let start = read.cycle.start;
        let earlier = self
            .cycles(&read.sim)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|past| past.end <= start)
            .take(EARLIER)
            .collect();
        Ok(Usage {
            sim: read.sim,
            cycle_day: read.cycle_day,
            cycle: read.cycle,
            day: read.day,
            earlier,
        })
    }
}

/// Follows divergence for as long as `updates` is heard: what it reports,
/// or None while it does not run.
pub async fn follow(updates: Sender<Option<(Link, Usage)>>) {
    loop {
        if let Err(error) = follow_divergence(&updates).await {
            if updates.is_closed() {
                return;
            }
            eprintln!("settings: following divergence: {error}");
            let _ = updates.send(None).await;
            async_io::Timer::after(RETRY).await;
        }
    }
}

/// Follows divergence until it starts or stops.
async fn follow_divergence(updates: &Sender<Option<(Link, Usage)>>) -> zbus::Result<()> {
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
    let mut signals = changes(&bus).await?;
    let link = Link { bus };
    loop {
        send(Some((link.clone(), link.read().await?))).await?;
        let changed = async { signals.next().await.is_some() }
            .or(async { owners.next().await.map(|_| false).unwrap_or(false) })
            .await;
        if !changed {
            return Ok(());
        }
        async_io::Timer::after(SETTLE).await;
        while let Some(Some(_)) = futures_lite::future::poll_once(signals.next()).await {}
    }
}

/// Usage1's property changes.
async fn changes(bus: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(NAME)?
        .path(PATH)?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .arg(0, USAGE)?
        .build();
    MessageStream::for_match_rule(rule, bus, Some(64)).await
}

/// Reads divergence on a phone and prints it: `cargo test -- --ignored
/// --nocapture reads_divergence`.
#[cfg(test)]
#[test]
#[ignore]
fn reads_divergence() {
    let (updates, receiver) = async_channel::unbounded();
    futures_lite::future::block_on(
        async {
            follow_divergence(&updates).await.unwrap();
        }
        .or(async {
            async_io::Timer::after(Duration::from_secs(2)).await;
        }),
    );
    while let Ok(update) = receiver.try_recv() {
        println!("{:#?}", update.map(|(_, usage)| usage));
    }
}
