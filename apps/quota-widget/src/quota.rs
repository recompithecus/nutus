//! CLIProxyAPI's quota reading, and every judgement the widget draws from it.
//!
//! Ported from Forgerie's account meters (`quotaData.ts`); the rules are the
//! same. Nothing here draws, reads the network or asks for the time: callers
//! pass `now`.

use jiff::Timestamp;
use serde::{Deserialize, Deserializer};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// A reading this old is doubted: it is dimmed and says its age.
const STALE_AFTER: i64 = 5 * MINUTE;

/// Window ids in ascending window length. One the router adds later comes
/// after these, in the order it arrived.
const WINDOW_ORDER: [&str; 8] = [
    "five_hour",
    "seven_day",
    "antigravity_gemini",
    "antigravity_claude",
    "antigravity_gpt_oss",
    "elevenlabs_credits",
    "openrouter_key_limit",
    "openrouter_credits",
];

/// How far off an even spend a window may be, in points of its allowance,
/// before it is a problem, on either side.
pub const PACE_MARGIN: f64 = 8.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    version: u32,
    pub updated_at: Timestamp,
    pub providers: Vec<Provider>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Provider {
    pub id: String,
    pub accounts: Vec<Account>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Account {
    /// The router can use it. It takes one whose week is spent out of
    /// service too.
    pub available: bool,
    pub selected: bool,
    pub windows: Vec<Window>,
    /// The refills the provider banked for it. One that cannot be read is
    /// dropped rather than failing the whole reading.
    #[serde(default, deserialize_with = "lenient")]
    pub resets: Option<Resets>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resets {
    /// One instant per unused refill.
    pub expires_at: Vec<Timestamp>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub id: String,
    pub name: String,
    pub remaining_percent: f64,
    pub resets_at: Option<Timestamp>,
    /// Dollars left, on a balance only.
    #[serde(default, deserialize_with = "lenient")]
    pub remaining_amount: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub length_seconds: Option<f64>,
}

/// An optional part in a shape this does not know is as good as absent.
fn lenient<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

impl Reading {
    /// The router's answer. `None` for one outside the contract.
    pub fn parse(body: &str) -> Option<Self> {
        let reading: Self = serde_json::from_str(body).ok()?;
        let sound = reading.version == 1
            && reading
                .providers
                .iter()
                .flat_map(|provider| &provider.accounts)
                .flat_map(|account| &account.windows)
                .all(|window| (0.0..=100.0).contains(&window.remaining_percent));
        sound.then_some(reading)
    }

    pub fn provider(&self, id: &str) -> Option<&Provider> {
        self.providers.iter().find(|provider| provider.id == id)
    }

    /// How old the reading is, once that is old enough to doubt it.
    pub fn stale_for(&self, now: Timestamp) -> Option<i64> {
        let age = until(now, self.updated_at);
        (age >= STALE_AFTER).then_some(age)
    }
}

/// Milliseconds from `now` to `at`.
pub fn until(at: Timestamp, now: Timestamp) -> i64 {
    at.as_millisecond() - now.as_millisecond()
}

impl Window {
    /// A pool that answers or refuses and never reports a level. A bar would
    /// claim a measurement the provider does not make.
    pub fn unmetered(&self) -> bool {
        self.id == "antigravity_gemini"
    }

    /// Whether it is a share of an allowance: what a lane draws.
    pub fn metered(&self) -> bool {
        !self.unmetered() && self.remaining_amount.is_none()
    }

    pub fn rank(&self) -> usize {
        WINDOW_ORDER
            .iter()
            .position(|id| *id == self.id)
            .unwrap_or(WINDOW_ORDER.len())
    }

    /// How long it runs, in seconds: what the router says, else what a known
    /// id means, else nothing rather than a guess.
    fn seconds(&self) -> Option<f64> {
        self.length_seconds
            .filter(|seconds| *seconds > 0.0)
            .or(match self.id.as_str() {
                "five_hour" => Some(5.0 * 3600.0),
                "seven_day" => Some(7.0 * 86400.0),
                _ => None,
            })
    }

    /// Its short name: `5h`, `7d`, `Fable`, else the router's own.
    pub fn label(&self) -> String {
        if self.id == "weekly_fable" {
            // As long as the week, so its length would say "7d" twice.
            return "Fable".to_owned();
        }
        let whole = |unit: f64| {
            self.seconds()
                .map(|seconds| seconds / unit)
                .filter(|count| *count >= 1.0 && count.fract() == 0.0)
        };
        whole(86400.0)
            .map(|days| format!("{days}d"))
            .or_else(|| whole(3600.0).map(|hours| format!("{hours}h")))
            .unwrap_or_else(|| self.name.clone())
    }

    /// The share of the window still to run. `None` without a length or a
    /// reset, and once the reset has passed: zero there would paint every
    /// account of an old reading as about to waste its allowance.
    fn pace_fraction(&self, now: Timestamp) -> Option<f64> {
        let left = until(self.resets_at?, now) as f64 / 1000.0;
        (left > 0.0).then_some((left / self.seconds()?).min(1.0))
    }
}

/// Where a window stands against an even spend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    /// No length, or the reset has passed: no cut and no verdict.
    Unpaced,
    /// Nothing left.
    Drained {
        pace: f64,
    },
    /// Runs out before the window turns over.
    Dry {
        pace: f64,
    },
    /// Credit will expire unspent.
    Loss {
        pace: f64,
    },
    Even {
        pace: f64,
    },
}

impl Standing {
    fn at(remaining: f64, pace: f64) -> Self {
        if remaining <= 0.0 {
            Self::Drained { pace }
        } else if remaining - pace >= PACE_MARGIN {
            Self::Loss { pace }
        } else if pace - remaining >= PACE_MARGIN {
            Self::Dry { pace }
        } else {
            Self::Even { pace }
        }
    }

    /// The level an even spend would have left, in points.
    pub fn pace(self) -> Option<f64> {
        match self {
            Self::Unpaced => None,
            Self::Drained { pace }
            | Self::Dry { pace }
            | Self::Loss { pace }
            | Self::Even { pace } => Some(pace),
        }
    }
}

/// One window read across several accounts of one plan, as if they were one
/// account that many times as large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    /// The share left, 0 to 100.
    pub remaining: f64,
    pub standing: Standing,
    /// Points of one account's 100 that reset unused at one account's pace.
    pub lost: f64,
    /// When the first of those points reset.
    pub lost_at: Option<Timestamp>,
    pub soonest: Option<Timestamp>,
    /// How many times one account's even spend loses nothing.
    pub rate: Option<f64>,
}

/// Where a pool of accounts stands against one account's even spend.
///
/// The router sends all work to the account that resets soonest, so a pool is
/// spent one account at a time. This plays the windows forward at one
/// account's rate, soonest reset first: a point spent before its account
/// resets falls before the pace mark, and one still there falls past it and
/// counts as lost. The pool runs dry only if it empties before the soonest
/// reset refills it. For one account this is that account's own standing.
///
/// Every account is taken to have the same allowance. A window with no pace
/// leaves the whole pool without one.
pub fn pool(windows: &[&Window], now: Timestamp) -> Pool {
    let count = windows.len().max(1) as f64;
    let remaining = windows.iter().map(|w| w.remaining_percent).sum::<f64>() / count;
    let soonest = windows.iter().filter_map(|w| w.resets_at).min();
    let unpaced = Pool {
        remaining,
        standing: Standing::Unpaced,
        lost: 0.0,
        lost_at: None,
        soonest,
        rate: None,
    };
    struct Share {
        points: f64,
        /// Seconds until its reset.
        left: f64,
        length: f64,
        resets_at: Timestamp,
    }
    let shares: Option<Vec<Share>> = windows
        .iter()
        .map(|window| {
            let length = window.seconds()?;
            Some(Share {
                points: window.remaining_percent,
                left: window.pace_fraction(now)? * length,
                length,
                resets_at: window.resets_at?,
            })
        })
        .collect();
    let Some(mut shares) = shares.filter(|shares| !shares.is_empty()) else {
        return unpaced;
    };
    shares.sort_by(|a, b| a.left.total_cmp(&b.left));
    // One account's even spend, in points a second. The accounts share a
    // plan, so the first one's length speaks for all.
    let per_second = 100.0 / shares[0].length;
    let (mut cursor, mut spent, mut lost, mut due) = (0.0_f64, 0.0, 0.0, 0.0);
    let mut rate = 0.0_f64;
    let mut lost_at = None;
    for share in &shares {
        due += share.points;
        rate = rate.max(due / (per_second * share.left));
        let used = share
            .points
            .min((share.left - cursor).max(0.0) * per_second);
        cursor = if used >= share.points {
            cursor + share.points / per_second
        } else {
            cursor.max(share.left)
        };
        spent += used;
        // A hair of float error is not a loss.
        if share.points - used > 1e-6 {
            lost += share.points - used;
            lost_at = lost_at.or(Some(share.resets_at));
        }
    }
    let shortfall = (per_second * shares[0].left - due).max(0.0);
    let pace = ((spent + shortfall) / count).min(100.0);
    Pool {
        remaining,
        standing: Standing::at(remaining, pace),
        lost,
        lost_at,
        soonest,
        rate: Some(rate),
    }
}

/// What is left to spend in whole dollars, rounded down so it never claims
/// more than the account pays out. An almost empty balance is not `$0`.
pub fn dollars(amount: f64) -> String {
    if amount <= 0.0 {
        "$0".to_owned()
    } else if amount < 1.0 {
        "<$1".to_owned()
    } else {
        format!("${}", amount.floor())
    }
}

/// A countdown in one unit, never two: `45m`, `3h`, `2d`.
pub fn span(milliseconds: i64) -> String {
    let round = |unit: i64| (milliseconds as f64 / unit as f64).round().max(1.0);
    if milliseconds <= 0 {
        "now".to_owned()
    } else if milliseconds < HOUR {
        format!("{}m", round(MINUTE))
    } else if round(HOUR) < 24.0 {
        format!("{}h", round(HOUR))
    } else {
        format!("{}d", round(DAY))
    }
}

/// How long ago, in words: `12 min ago`, `3 hours ago`, `2 days ago`.
pub fn ago(milliseconds: i64) -> String {
    let (count, one, many) = if milliseconds < HOUR {
        (milliseconds / MINUTE, "min", "min")
    } else if milliseconds < DAY {
        (milliseconds / HOUR, "hour", "hours")
    } else {
        (milliseconds / DAY, "day", "days")
    };
    let count = count.max(1);
    format!("{count} {} ago", if count == 1 { one } else { many })
}

#[cfg(test)]
#[path = "quota_tests.rs"]
mod tests;
