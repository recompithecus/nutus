//! What the widget shows of a reading: one row for each service, folded over
//! its accounts. Ported from Forgerie's `meterModel.ts`, pooled as its
//! sidebar was. Pure: the caller passes the time.

use jiff::Timestamp;

use crate::quota::{self, Account, Pool, Provider, Reading, Standing, Window};

/// A banked refill that lapses within this long is flagged.
const REFILL_SOON: i64 = 3 * 24 * 60 * 60 * 1000;
/// Past this many times the natural rate, "very bad" and "worse" are the
/// same instruction, so the heat stops there.
const HEAT_RATE_CAP: f64 = 8.0;
/// A balance of this many dollars or less is low.
const LOW_BALANCE: f64 = 2.0;

/// How a time or an amount is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// Credit will expire unspent, or a balance runs low.
    Warning,
    /// It runs out early, or is out.
    Bad,
}

/// The colour of a service's mark and its refill count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    None,
    /// A refill is banked.
    Refill,
    /// One lapses within three days.
    Soon,
}

/// One window of a service.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: String,
    pub label: String,
    /// Whole points left.
    pub remaining: u8,
    pub standing: Standing,
    /// How hard the credit past an even spend burns, 0 to 1.
    pub heat: f32,
    /// Until the reset the lane is about; empty when there is none.
    pub clock: String,
    pub tone: Tone,
}

/// Claude or Codex.
#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub mark: Mark,
    pub tint: Tint,
    pub refills: usize,
    /// Empty when no account can say anything.
    pub lanes: Vec<Lane>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Claude,
    Codex,
    OpenRouter,
    Gemini,
}

/// OpenRouter's prepaid credit.
#[derive(Clone, Debug, PartialEq)]
pub struct Credit {
    pub amount: String,
    pub tone: Tone,
}

/// Gemini's accounts: each answers or refuses.
#[derive(Clone, Debug, PartialEq)]
pub struct Gemini {
    pub answering: Vec<bool>,
    /// Until the first refusing one is back; empty when all answer.
    pub back: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub services: Vec<Service>,
    pub credit: Option<Credit>,
    pub gemini: Option<Gemini>,
}

impl Board {
    pub fn new(reading: &Reading, now: Timestamp) -> Self {
        let service = |id, mark| {
            reading
                .provider(id)
                .filter(|provider| !provider.accounts.is_empty())
                .map(|provider| Service::new(mark, provider, now))
        };
        Self {
            services: [
                service("claude", Mark::Claude),
                service("codex", Mark::Codex),
            ]
            .into_iter()
            .flatten()
            .collect(),
            credit: reading.provider("openrouter").and_then(Credit::new),
            gemini: reading
                .provider("antigravity")
                .and_then(|provider| Gemini::new(provider, now)),
        }
    }

    pub fn refills(&self) -> usize {
        self.services.iter().map(|service| service.refills).sum()
    }
}

impl Service {
    fn new(mark: Mark, provider: &Provider, now: Timestamp) -> Self {
        // A spent account keeps its refills, and that is when they matter:
        // count them over every account, in service or not.
        let refills: Vec<Timestamp> = provider
            .accounts
            .iter()
            .filter_map(|account| account.resets.as_ref())
            .flat_map(|resets| resets.expires_at.iter().copied())
            .filter(|expires| quota::until(*expires, now) > 0)
            .collect();
        let tint = match refills.iter().min() {
            None => Tint::None,
            Some(first) if quota::until(*first, now) <= REFILL_SOON => Tint::Soon,
            Some(_) => Tint::Refill,
        };
        Self {
            mark,
            tint,
            refills: refills.len(),
            lanes: lanes(&shown(provider), now),
        }
    }

    /// The one lane a small tile has room for: the week, else the first.
    pub fn main_lane(&self) -> Option<&Lane> {
        self.lanes
            .iter()
            .find(|lane| lane.id == "seven_day")
            .or(self.lanes.first())
    }
}

/// The accounts a service's lanes are folded from: those in service. With
/// none, the spent one that is back first, so the row says when.
fn shown(provider: &Provider) -> Vec<&Account> {
    let serving: Vec<&Account> = provider
        .accounts
        .iter()
        .filter(|account| account.available)
        .collect();
    if !serving.is_empty() {
        return serving;
    }
    provider
        .accounts
        .iter()
        .filter_map(|account| Some((back_at(account)?, account)))
        .min_by_key(|(back, _)| *back)
        .map(|(_, account)| account)
        .into_iter()
        .collect()
}

/// When an account's last spent window resets; `None` when none is spent.
fn back_at(account: &Account) -> Option<Timestamp> {
    account
        .windows
        .iter()
        .filter(|window| window.metered() && window.remaining_percent <= 0.0)
        .filter_map(|window| window.resets_at)
        .max()
}

/// One lane for each window any of the accounts has, shortest first.
fn lanes(accounts: &[&Account], now: Timestamp) -> Vec<Lane> {
    let mut windows: Vec<&Window> = accounts
        .iter()
        .flat_map(|account| &account.windows)
        .filter(|window| window.metered())
        .collect();
    windows.sort_by_key(|window| window.rank());
    let mut ids: Vec<&str> = Vec::new();
    for window in &windows {
        if !ids.contains(&window.id.as_str()) {
            ids.push(&window.id);
        }
    }
    ids.into_iter()
        .map(|id| {
            let same: Vec<&Window> = windows
                .iter()
                .copied()
                .filter(|window| window.id == id)
                .collect();
            Lane::new(&same, now)
        })
        .collect()
}

impl Lane {
    fn new(windows: &[&Window], now: Timestamp) -> Self {
        let Pool {
            remaining,
            standing,
            lost_at,
            soonest,
            rate,
            ..
        } = quota::pool(windows, now);
        let loss = matches!(standing, Standing::Loss { .. });
        // The clock names the reset the news is about: the first loss, else
        // the soonest refill.
        let reset = if loss { lost_at } else { soonest };
        Self {
            id: windows[0].id.clone(),
            label: windows[0].label(),
            remaining: remaining.round().clamp(0.0, 100.0) as u8,
            standing,
            heat: rate.filter(|_| loss).map_or(0.0, heat),
            clock: reset.map_or_else(String::new, |at| quota::span(quota::until(at, now))),
            tone: match standing {
                Standing::Drained { .. } | Standing::Dry { .. } => Tone::Bad,
                // Spent, though nothing says how long its window runs.
                Standing::Unpaced if remaining <= 0.0 => Tone::Bad,
                Standing::Loss { .. } => Tone::Warning,
                Standing::Unpaced | Standing::Even { .. } => Tone::Plain,
            },
        }
    }
}

/// The heat by rate rather than by deadline, so it reads the same on a
/// five-hour lane and a seven-day one.
fn heat(rate: f64) -> f32 {
    if rate <= 1.0 {
        return 0.0;
    }
    (rate.ln() / HEAT_RATE_CAP.ln()).min(1.0) as f32
}

impl Credit {
    /// The balance of the key the router reports as having the most.
    fn new(provider: &Provider) -> Option<Self> {
        let account = provider
            .accounts
            .iter()
            .find(|account| account.selected)
            .or(provider.accounts.first())?;
        let amount = account
            .windows
            .iter()
            .filter_map(|window| Some((window.rank(), window.remaining_amount?)))
            .filter(|(_, amount)| *amount >= 0.0)
            // The credits come after a key's own limit.
            .max_by_key(|(rank, _)| *rank)?
            .1;
        Some(Self {
            amount: quota::dollars(amount),
            tone: if amount <= 0.0 {
                Tone::Bad
            } else if amount <= LOW_BALANCE {
                Tone::Warning
            } else {
                Tone::Plain
            },
        })
    }
}

impl Gemini {
    /// `None` when no account is in service: there is nothing to route to.
    fn new(provider: &Provider, now: Timestamp) -> Option<Self> {
        let windows: Vec<&Window> = provider
            .accounts
            .iter()
            .filter(|account| account.available)
            .flat_map(|account| &account.windows)
            .filter(|window| window.unmetered())
            .collect();
        if windows.is_empty() {
            return None;
        }
        let mut answering: Vec<bool> = windows
            .iter()
            .map(|window| window.remaining_percent > 0.0)
            .collect();
        // The ones that answer first.
        answering.sort_by_key(|answers| !answers);
        let back = windows
            .iter()
            .filter(|window| window.remaining_percent <= 0.0)
            .filter_map(|window| window.resets_at)
            .min();
        Some(Self {
            answering,
            back: back.map_or_else(String::new, |at| quota::span(quota::until(at, now))),
        })
    }
}

/// Why there is no fresh reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The router did not answer.
    Unreachable,
    /// It answered with something else than a reading.
    Unreadable,
}

impl Trouble {
    pub fn words(self) -> &'static str {
        match self {
            Self::Unreachable => "Can't reach quota",
            Self::Unreadable => "Can't read quota",
        }
    }
}

/// Everything a tile can show.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Quota {
        board: Board,
        old: Option<Old>,
    },
    /// There never was a reading.
    Trouble(Trouble),
}

/// How old an old reading is, and what keeps a new one away.
#[derive(Clone, Debug, PartialEq)]
pub struct Old {
    pub age: String,
    pub trouble: Option<Trouble>,
}

impl Face {
    /// `None` until the first answer: the shell shows its own placeholder.
    pub fn new(
        reading: Option<&Reading>,
        trouble: Option<Trouble>,
        now: Timestamp,
    ) -> Option<Self> {
        let Some(reading) = reading else {
            return trouble.map(Self::Trouble);
        };
        Some(Self::Quota {
            board: Board::new(reading, now),
            old: reading.stale_for(now).map(|age| Old {
                age: quota::ago(age),
                trouble,
            }),
        })
    }
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
