//! divergence's names and one read of its open cycle, shared by Settings
//! (`usage.rs`) and src/bin/data-usage-notifier.rs, which takes this file
//! as it is beside `pace.rs`.

use std::collections::HashMap;

use zbus::Connection;
use zbus::zvariant::OwnedValue;

use super::day::Day;
use super::pace::{Cycle, Phase};

pub const NAME: &str = "org.divergence";
pub const PATH: &str = "/org/divergence";
pub const USAGE: &str = "org.divergence.Usage1";

/// What one read of `Usage1` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// The SIM in use: dmail's SIM id; empty while none is known.
    pub sim: String,
    pub cycle_day: u8,
    pub cycle: Cycle,
    pub day: Day,
}

/// Reads `Usage1`'s properties and the open cycle's days.
pub async fn read(bus: &Connection) -> zbus::Result<Read> {
    let props: HashMap<String, OwnedValue> = bus
        .call_method(
            Some(NAME),
            PATH,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &(USAGE,),
        )
        .await?
        .body()
        .deserialize()?;
    fn get<T: TryFrom<OwnedValue>>(props: &HashMap<String, OwnedValue>, name: &str) -> Option<T> {
        props
            .get(name)
            .and_then(|value| value.try_clone().ok()?.try_into().ok())
    }
    let days: Vec<(i64, u64, u64)> = bus
        .call_method(Some(NAME), PATH, Some(USAGE), "ListDays", &())
        .await?
        .body()
        .deserialize()?;
    let (rx, tx): (u64, u64) = get(&props, "Used").unwrap_or_default();
    Ok(Read {
        sim: get(&props, "Sim").unwrap_or_default(),
        cycle_day: get(&props, "CycleDay").unwrap_or(1),
        day: Day {
            allowance: get(&props, "HasDayAllowance")
                .unwrap_or(false)
                .then(|| get(&props, "DayAllowance").unwrap_or(0)),
            used: get(&props, "DayUsed").unwrap_or(0),
        },
        cycle: Cycle {
            start: get(&props, "CycleStart").unwrap_or(0),
            end: get(&props, "CycleEnd").unwrap_or(0),
            total: get(&props, "Total").unwrap_or(rx + tx),
            counted: rx + tx,
            warning: get(&props, "WarningBytes").unwrap_or(0),
            limit: get(&props, "LimitBytes").unwrap_or(0),
            phase: Phase::parse(&get::<String>(&props, "State").unwrap_or_default()),
            days: days
                .into_iter()
                .map(|(day, rx, tx)| (day, rx + tx))
                .collect(),
        },
    })
}

/// Calls a `Usage1` method that answers nothing.
pub async fn call<B>(bus: &Connection, method: &str, body: &B) -> zbus::Result<()>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    bus.call_method(Some(NAME), PATH, Some(USAGE), method, body)
        .await?;
    Ok(())
}
