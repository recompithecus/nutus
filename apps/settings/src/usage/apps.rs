//! Mobile data app by app: what the service reports of each, the order and
//! the words of the list, and the card for an app that reached its own
//! limit. Pure, but for the calendar; src/bin/data-usage-notifier.rs takes
//! this file as it is beside `pace.rs`.

use denial_look::words::{fill, tr};

use super::pace::{self, MB};

/// Every Android app, which the service counts and stops as one.
pub const ANDROID: &str = "droidloom.desktop";

/// The step a limit moves in, and its least value.
pub const LIMIT_STEP: u64 = 100 * MB;
/// A limit just turned on starts at the next of these above the use.
const LIMIT_START: u64 = 500 * MB;
/// The limit's bar reaches at least this far.
const LIMIT_REACH: u64 = 2_000 * MB;

/// How an app stands now, as the service numbers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Running,
    /// Data Saver stops it.
    Saver,
    /// Its own setting stops it.
    Setting,
    /// It reached its limit.
    Limit,
    /// Past its limit, which is lifted until the cycle ends.
    Lifted,
}

impl State {
    pub fn parse(state: u8) -> Self {
        match state {
            1 => State::Saver,
            2 => State::Setting,
            3 => State::Limit,
            4 => State::Lifted,
            _ => State::Running,
        }
    }
}

/// When an app may use mobile data off screen: the service's one setting,
/// which the sheet shows as two switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// While Data Saver is off.
    #[default]
    Follow,
    Always,
    Never,
}

impl Background {
    pub fn parse(value: u8) -> Self {
        match value {
            1 => Background::Always,
            2 => Background::Never,
            _ => Background::Follow,
        }
    }

    pub fn wire(self) -> u8 {
        match self {
            Background::Follow => 0,
            Background::Always => 1,
            Background::Never => 2,
        }
    }

    /// The "Background data" switch.
    pub fn allowed(self) -> bool {
        self != Background::Never
    }

    /// The "Unrestricted data" switch.
    pub fn unrestricted(self) -> bool {
        self == Background::Always
    }

    /// The setting the two switches make. With background data off,
    /// unrestricted says nothing.
    pub fn of(allowed: bool, unrestricted: bool) -> Self {
        match (allowed, unrestricted) {
            (false, _) => Background::Never,
            (true, true) => Background::Always,
            (true, false) => Background::Follow,
        }
    }
}

/// One app as the service reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// Its desktop entry's id.
    pub id: String,
    pub mobile: bool,
    pub background: Background,
    /// 0 for none.
    pub limit: u64,
    /// Bytes this cycle while it was on screen, and while it was not.
    pub front: u64,
    pub back: u64,
    pub state: State,
}

impl App {
    /// An app the service has not seen yet: nothing used, nothing set.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            mobile: true,
            background: Background::default(),
            limit: 0,
            front: 0,
            back: 0,
            state: State::default(),
        }
    }

    pub fn total(&self) -> u64 {
        self.front.saturating_add(self.back)
    }

    /// Its limit is lifted until the cycle ends. Data Saver's stop and the
    /// app's own hide that in `state`, but an app past its limit and not
    /// stopped by it can only be lifted.
    pub fn lifted(&self) -> bool {
        self.state == State::Lifted
            || (self.mobile
                && self.limit > 0
                && self.total() >= self.limit
                && self.state != State::Limit)
    }

    /// The line under its name in the list; `end` is the cycle's end.
    pub fn line(&self, saver: bool, end: i64) -> Option<String> {
        if !self.mobile {
            return Some(tr("Mobile data off").to_owned());
        }
        match self.state {
            State::Limit => Some(pace::fill_amount(
                "Off, reached its {limit} limit",
                self.limit,
            )),
            State::Saver => Some(tr("Stopped now").to_owned()),
            _ if self.background == Background::Never => {
                Some(tr("Blocked in the background").to_owned())
            }
            _ if self.lifted() => Some(no_limit_until(end)),
            _ if saver && self.background == Background::Always => {
                Some(tr("Allowed in the background").to_owned())
            }
            _ => None,
        }
    }

    /// The limit a tap on its switch sets: the next step above the use.
    pub fn first_limit(&self) -> u64 {
        (self.total() / LIMIT_START + 1) * LIMIT_START
    }

    /// Where the limit's bar ends: past the use and the limit in force.
    pub fn limit_reach(&self) -> u64 {
        let far = self.total().max(self.limit);
        LIMIT_REACH.max((far / LIMIT_START + 1) * LIMIT_START)
    }
}

/// "180 MB"; what is there but rounds to nothing is "Under 1 MB".
pub fn size(bytes: u64) -> String {
    if (1..MB / 2).contains(&bytes) {
        return tr("Under 1 MB").to_owned();
    }
    pace::amount(bytes)
}

/// The limit at `level` (0 to 1) of a bar that ends at `reach`.
pub fn limit_at(level: f32, reach: u64) -> u64 {
    let steps = (reach / LIMIT_STEP) as f32;
    (level.clamp(0.0, 1.0) * steps).round().max(1.0) as u64 * LIMIT_STEP
}

/// "No limit until Jan 1".
pub fn no_limit_until(end: i64) -> String {
    fill("No limit until {date}", &[("date", &pace::day(end))])
}

/// Sorts apps for the list: the most data first, then those that used none
/// by name.
pub fn sort<T>(apps: &mut [T], app: impl Fn(&T) -> &App, name: impl Fn(&T) -> &str) {
    apps.sort_by_cached_key(|each| {
        (
            std::cmp::Reverse(app(each).total()),
            name(each).to_lowercase(),
        )
    });
}

/// The line under the Data Saver switch: who is stopped now, by name.
pub fn saver_line(on: bool, stopped: &[&str]) -> String {
    if !on {
        return tr("Off. Apps can use mobile data in the background").to_owned();
    }
    match stopped {
        [] => tr("No app is stopped now").to_owned(),
        [a] => fill("{app} is stopped now", &[("app", a)]),
        [a, b] => fill("{a} and {b} are stopped now", &[("a", a), ("b", b)]),
        [a, b, c] => fill(
            "{a}, {b} and {c} are stopped now",
            &[("a", a), ("b", b), ("c", c)],
        ),
        [a, b, rest @ ..] => fill(
            "{a}, {b} and {count} more are stopped now",
            &[("a", a), ("b", b), ("count", &rest.len().to_string())],
        ),
    }
}

/// The card for an app that reached its limit: its title, its text, and its
/// actions' keys and labels.
#[allow(dead_code, reason = "the notifier's")]
pub struct LimitCard {
    pub summary: String,
    pub body: String,
    pub actions: [(&'static str, String); 2],
}

/// The card's answers, by key.
#[allow(dead_code, reason = "the notifier's")]
pub const LIFT: &str = "lift";
#[allow(dead_code, reason = "the notifier's")]
pub const CHANGE: &str = "change";

#[allow(dead_code, reason = "the notifier's")]
pub fn limit_card(app: &App, name: &str, end: i64) -> LimitCard {
    let day = pace::day(end);
    let used = pace::amount(app.total());
    let (summary, body) = if app.id == ANDROID {
        (
            tr("Android apps reached their limit").to_owned(),
            fill(
                "They used {used}, so their mobile data is off until {date}. Wi\u{2011}Fi still works.",
                &[("used", &used), ("date", &day)],
            ),
        )
    } else {
        (
            fill("{app} reached its limit", &[("app", name)]),
            fill(
                "It used {used}, so its mobile data is off until {date}. Wi\u{2011}Fi still works.",
                &[("used", &used), ("date", &day)],
            ),
        )
    };
    LimitCard {
        summary,
        body,
        actions: [
            (LIFT, no_limit_until(end)),
            (CHANGE, tr("Change limit").to_owned()),
        ],
    }
}

/// The cycle's first moment and the next one's: divergence's while it holds
/// `now`, else the calendar month, as the service counts too.
pub fn cycle(known: Option<(i64, i64)>, now: i64) -> (i64, i64) {
    known
        .filter(|&(start, end)| start <= now && now < end)
        .unwrap_or_else(|| (pace::month_start(now, 0), pace::month_start(now, 1)))
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
