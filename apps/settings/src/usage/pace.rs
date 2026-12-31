//! A SIM's cycle and its pace: what the Data usage page and the data usage
//! notifier say about it. Pure: it reads a `Cycle` and the time, and works
//! out the forecast and its words. src/bin/data-usage-notifier.rs takes
//! this file as it is, so it names nothing else of Settings.
//!
//! The forecast is the cycle's use so far, spread evenly, carried on to the
//! cycle's end. It waits for `PACE_AFTER_DAYS` whole days of counting: from
//! the cycle's start, or from the first day this phone counted when it began
//! counting in the middle of the cycle. A total corrected to the carrier's
//! figure covers the whole cycle, so it counts from the cycle's start.

use denial_look::words::{fill, tr};

pub const MB: u64 = 1_000_000;
pub const GB: u64 = 1_000_000_000;
pub const DAY: i64 = 86_400;
/// The forecast waits for this many whole days of counting.
pub const PACE_AFTER_DAYS: i64 = 3;

/// Where the SIM stands against its warning and limit, as divergence's
/// `State` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Ok,
    /// At or past the warning, below the limit.
    Warning,
    /// The limit was reached and mobile data is still on.
    Reached,
    /// The limit took mobile data down.
    Cut,
    /// Turned on after the limit: no limit until the cycle ends.
    Overridden,
}

impl Phase {
    pub fn parse(state: &str) -> Self {
        match state {
            "warning" => Phase::Warning,
            "reached" => Phase::Reached,
            "cut" => Phase::Cut,
            "overridden" => Phase::Overridden,
            _ => Phase::Ok,
        }
    }

    /// The limit still guards the cycle: data goes off when it is reached.
    pub fn armed(self) -> bool {
        matches!(self, Phase::Ok | Phase::Warning)
    }

    /// Past the limit, mobile data on or off.
    pub fn at_limit(self) -> bool {
        matches!(self, Phase::Reached | Phase::Cut)
    }
}

/// One SIM's open cycle, as divergence reports it. Times are Unix seconds,
/// sizes bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cycle {
    pub start: i64,
    /// The next cycle's first moment.
    pub end: i64,
    /// What the limit counts: `counted`, or the carrier's figure.
    pub total: u64,
    /// Received and sent as this phone counted them.
    pub counted: u64,
    /// 0 for none.
    pub warning: u64,
    /// 0 for none.
    pub limit: u64,
    pub phase: Phase,
    /// Each day with traffic, oldest first: its first moment and its bytes.
    pub days: Vec<(i64, u64)>,
}

/// The forecast at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Where the count starts: the cycle's start, or the first day counted.
    pub since: i64,
    /// Enough days counted for a forecast.
    pub ready: bool,
    /// The first moment a forecast shows.
    pub ready_at: i64,
    /// Bytes per second so far.
    pub rate: f64,
    /// The cycle's total at its end at this rate.
    pub projected: u64,
    /// When this rate reaches the limit, while the limit still guards the
    /// cycle and is not reached yet.
    pub cross: Option<i64>,
}

impl Cycle {
    /// The total was set to the carrier's figure.
    pub fn corrected(&self) -> bool {
        self.total != self.counted
    }

    pub fn pace(&self, now: i64) -> Pace {
        let first = self.days.first().map(|&(day, _)| day);
        let since = match first {
            Some(day) if !self.corrected() => day.max(self.start),
            _ => self.start,
        };
        let elapsed = (now - since).max(1);
        let ready = elapsed >= PACE_AFTER_DAYS * DAY;
        let rate = self.total as f64 / elapsed as f64;
        let left = (self.end - now).max(0) as f64;
        let projected = self.total + (rate * left) as u64;
        let cross = (ready
            && self.phase.armed()
            && self.limit > 0
            && self.total < self.limit
            && projected > self.limit
            && rate > 0.0)
            .then(|| now + ((self.limit - self.total) as f64 / rate) as i64);
        Pace {
            since,
            ready,
            ready_at: since + PACE_AFTER_DAYS * DAY,
            rate,
            projected,
            cross,
        }
    }

    /// The cycle's last day, for "by Dec 31".
    pub fn last_day(&self) -> i64 {
        self.end - DAY / 2
    }
}

/// "No limit until Jan 1", when the cycle ends at `end`.
pub fn no_limit_until(end: i64) -> String {
    fill("No limit until {date}", &[("date", &day(end))])
}

/// What the page's lead offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// No limit until the cycle ends; data back on.
    Anyway,
    /// Mobile data off, through dmail.
    TurnOff,
}

impl Act {
    pub fn label(self, c: &Cycle) -> String {
        match self {
            Act::Anyway => no_limit_until(c.end),
            Act::TurnOff => tr("Turn off").to_owned(),
        }
    }
}

/// The page's lead: one sentence on where the cycle is going, the line
/// under it, and what can be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lead {
    pub title: String,
    pub line: String,
    pub act: Option<Act>,
}

pub fn lead(c: &Cycle, now: i64) -> Lead {
    let pace = c.pace(now);
    let over = fill("Starts over {date}.", &[("date", &day(c.end))]);
    let lead = |title: String, line: String, act: Option<Act>| Lead { title, line, act };
    match c.phase {
        Phase::Cut => {
            return lead(
                fill(
                    "Mobile data turned off at {limit}",
                    &[("limit", &amount(c.limit))],
                ),
                format!(
                    "{} {over}",
                    fill("{used} used.", &[("used", &amount(c.total))])
                ),
                Some(Act::Anyway),
            );
        }
        Phase::Reached => {
            return lead(
                tr("Limit reached, mobile data is still on").to_owned(),
                tr("The phone could not turn it off.").to_owned(),
                Some(Act::TurnOff),
            );
        }
        Phase::Overridden => {
            return lead(
                no_limit_until(c.end),
                fill(
                    "{used} used. Data stays on however much you use.",
                    &[("used", &amount(c.total))],
                ),
                None,
            );
        }
        Phase::Ok | Phase::Warning => {}
    }
    if !pace.ready {
        let mut line = fill(
            "The forecast starts on {date}.",
            &[("date", &day(pace.ready_at))],
        );
        if c.limit > 0 {
            line = format!(
                "{line} {}",
                fill("Limit {limit}.", &[("limit", &amount(c.limit))])
            );
        }
        return lead(
            fill(
                "{used} used since {date}",
                &[("used", &amount(c.total)), ("date", &day(pace.since))],
            ),
            line,
            None,
        );
    }
    let used = if c.limit > 0 {
        fill("{amount} used.", &[("amount", &of(c.total, c.limit))])
    } else {
        fill("{used} used.", &[("used", &amount(c.total))])
    };
    match pace.cross {
        Some(cross) => lead(
            fill(
                "At this pace, data turns off around {date}",
                &[("date", &day(cross))],
            ),
            format!("{used} {over}"),
            None,
        ),
        None => lead(
            fill(
                "On pace for {amount} by {date}",
                &[
                    ("amount", &amount(pace.projected)),
                    ("date", &day(c.last_day())),
                ],
            ),
            format!("{used} {over}"),
            None,
        ),
    }
}

/// "180 MB", "4.4 GB", "10 GB".
pub fn amount(bytes: u64) -> String {
    let (number, unit) = number(bytes);
    format!("{number} {unit}")
}

/// `template` with `{limit}` filled in with `bytes`: "Off at {limit}".
pub fn fill_amount(template: &'static str, bytes: u64) -> String {
    fill(template, &[("limit", &amount(bytes))])
}

/// "3.2 of 10 GB" in one unit, else "180 MB of 10 GB".
pub fn of(used: u64, limit: u64) -> String {
    let ((a, unit_a), (b, unit_b)) = (number(used), number(limit));
    if unit_a == unit_b {
        fill(
            "{used} of {limit}",
            &[("used", &a), ("limit", &format!("{b} {unit_b}"))],
        )
    } else {
        fill(
            "{used} of {limit}",
            &[("used", &amount(used)), ("limit", &amount(limit))],
        )
    }
}

/// A size as a number and its unit: whole MB below 1 GB, else GB to one
/// decimal without a trailing ".0".
fn number(bytes: u64) -> (String, &'static str) {
    if bytes < GB {
        return (((bytes + MB / 2) / MB).to_string(), "MB");
    }
    let tenths = (bytes + GB / 20) / (GB / 10);
    let text = if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    (text, "GB")
}

/// A size typed by the user: "8", "8 GB", "0.5", "500 MB". A bare number is
/// in GB.
pub fn parse_amount(text: &str) -> Option<u64> {
    let text = text.trim().to_ascii_lowercase();
    let (number, scale) = if let Some(n) = text.strip_suffix("gb") {
        (n, GB)
    } else if let Some(n) = text.strip_suffix("mb") {
        (n, MB)
    } else {
        (text.as_str(), GB)
    };
    let value: f64 = number.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value > 0.0 && value < 1e6).then(|| (value * scale as f64).round() as u64)
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// "Dec 31", in local time.
pub fn day(unix: i64) -> String {
    let tm = local(unix);
    let month = MONTHS[tm.tm_mon.clamp(0, 11) as usize];
    format!("{} {}", tr(month), tm.tm_mday)
}

/// "November", the month a cycle mostly falls in, in local time.
pub fn month(start: i64, end: i64) -> String {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let tm = local(start + (end - start) / 2);
    tr(NAMES[tm.tm_mon.clamp(0, 11) as usize]).to_owned()
}

/// The first moment of `unix`'s day, in local time.
pub fn day_start(unix: i64) -> i64 {
    midnight(local(unix))
}

/// The first moment of the month `ahead` months after `unix`'s, in local
/// time.
pub fn month_start(unix: i64, ahead: i32) -> i64 {
    let mut tm = local(unix);
    tm.tm_mon += ahead;
    tm.tm_mday = 1;
    midnight(tm)
}

/// The first moment of the day `tm` is in.
fn midnight(mut tm: libc::tm) -> i64 {
    (tm.tm_hour, tm.tm_min, tm.tm_sec) = (0, 0, 0);
    tm.tm_isdst = -1;
    // SAFETY: mktime reads and corrects this `tm` only.
    unsafe { libc::mktime(&mut tm) as i64 }
}

unsafe extern "C" {
    /// The C library's; the libc crate does not bind it.
    fn tzset();
}

fn local(unix: i64) -> libc::tm {
    // SAFETY: localtime_r writes only into `tm`; tzset reads the zone again.
    unsafe {
        tzset();
        let mut tm: libc::tm = std::mem::zeroed();
        let t = unix as libc::time_t;
        libc::localtime_r(&t, &mut tm);
        tm
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
