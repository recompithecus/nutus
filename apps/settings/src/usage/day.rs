//! The day's safe amount: what is left of the limit at midnight, shared out
//! over the days left. divergence works it out and says when the day passes
//! it; passing it never turns data off. This is what the page and the
//! once-a-day card say of it. Pure; src/bin/data-usage-notifier.rs takes
//! this file as it is beside `pace.rs`.

use denial_look::words::{fill, tr};

use super::pace::{self, Cycle, DAY, MB};

/// Today, as divergence reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// None without a limit, while it is lifted, and before the clock is
    /// known.
    pub allowance: Option<u64>,
    pub used: u64,
}

/// What the page says of today.
#[derive(Clone, Debug, PartialEq)]
pub struct Today {
    /// "710 MB left today".
    pub title: String,
    /// "of 755 MB".
    pub whole: String,
    /// The share of the day's amount used, 0 to 1.
    pub used: f32,
    /// What the days after today get.
    pub line: String,
}

/// The days of the cycle after today, and what each has if nothing more is
/// used today.
pub fn next(c: &Cycle, now: i64) -> (i64, u64) {
    let left = c.end - pace::day_start(now);
    // A day the clock changes is an hour off.
    let after = ((left + DAY / 2) / DAY - 1).max(0);
    let each = c.limit.saturating_sub(c.total) / after.max(1) as u64;
    (after, if after == 0 { 0 } else { each })
}

pub fn today(day: Day, c: &Cycle, now: i64) -> Option<Today> {
    let whole = day.allowance.filter(|_| c.phase.armed())?;
    let (after, each) = next(c, now);
    let each = pace::amount(each);
    let over = day.used > whole;
    let title = if over {
        fill(
            "{amount} over today",
            &[("amount", &pace::amount(day.used - whole))],
        )
    } else {
        fill(
            "{amount} left today",
            &[("amount", &pace::amount(whole - day.used))],
        )
    };
    let count = after.to_string();
    let line = match (after, over) {
        (0, _) => tr("Last day. This is all that is left of your limit.").to_owned(),
        (1, true) => fill("The last day has {amount}.", &[("amount", &each)]),
        (1, false) => fill(
            "Stop now, and the last day has {amount}.",
            &[("amount", &each)],
        ),
        (_, true) => fill(
            "The next {count} days have {amount} each.",
            &[("count", &count), ("amount", &each)],
        ),
        (_, false) => fill(
            "Stop now, and the next {count} days have {amount} each.",
            &[("count", &count), ("amount", &each)],
        ),
    };
    Some(Today {
        title,
        whole: fill("of {amount}", &[("amount", &pace::amount(whole))]),
        used: (day.used as f32 / whole.max(1) as f32).min(1.0),
        line,
    })
}

/// The once-a-day card's title and text. None on the cycle's last day, when
/// passing the day's amount is reaching the limit, which has its own card.
#[allow(dead_code, reason = "the notifier's")]
pub fn card(day: Day, c: &Cycle, now: i64) -> Option<(String, String)> {
    let whole = day.allowance.filter(|_| c.phase.armed())?;
    let (after, each) = next(c, now);
    let title = fill(
        "You passed today's {amount}",
        &[("amount", &pace::amount(whole))],
    );
    // At the moment the day is passed, the days after keep their share.
    let still = whole.abs_diff(each) < MB;
    let (count, each) = (after.to_string(), pace::amount(each));
    let line = match (after, still) {
        (0, _) => return None,
        (1, true) => fill(
            "Mobile data stays on. The last day still has {amount}. What you use from now comes off it.",
            &[("amount", &each)],
        ),
        (1, false) => fill(
            "Mobile data stays on. The last day has {amount}.",
            &[("amount", &each)],
        ),
        (_, true) => fill(
            "Mobile data stays on. The next {count} days still have {amount} each. What you use from now comes off them.",
            &[("count", &count), ("amount", &each)],
        ),
        (_, false) => fill(
            "Mobile data stays on. The next {count} days have {amount} each.",
            &[("count", &count), ("amount", &each)],
        ),
    };
    Some((title, line))
}

#[cfg(test)]
mod tests {
    use super::pace::{GB, Phase};
    use super::*;

    /// Dec 23 of a cycle of 31 days from 1970-12-01, 10 GB, 3.2 GB used
    /// before today.
    fn at(day: i64, before: u64, used: u64) -> (Day, Cycle, i64) {
        // SAFETY: every test sets the same value before reading local time.
        unsafe { std::env::set_var("TZ", "UTC") };
        let start = 334 * DAY;
        let left = (31 - day + 1) as u64;
        let limit = 10 * GB;
        let cycle = Cycle {
            start,
            end: start + 31 * DAY,
            total: before + used,
            limit,
            phase: Phase::Ok,
            ..Cycle::default()
        };
        let day_of = Day {
            allowance: Some((limit - before) / left),
            used,
        };
        (day_of, cycle, start + (day - 1) * DAY + DAY / 3)
    }

    #[test]
    fn today_says_what_is_left_and_what_the_next_days_get() {
        let (day, c, now) = at(23, 3200 * MB, 45 * MB);
        let t = today(day, &c, now).unwrap();
        assert_eq!(t.title, "711 MB left today");
        assert_eq!(t.whole, "of 756 MB");
        assert_eq!(t.line, "Stop now, and the next 8 days have 844 MB each.");
        let (day, c, now) = at(23, 3200 * MB, 900 * MB);
        let t = today(day, &c, now).unwrap();
        assert_eq!(t.title, "144 MB over today");
        assert_eq!(t.line, "The next 8 days have 738 MB each.");
        assert_eq!(t.used, 1.0);
    }

    #[test]
    fn the_last_day_has_all_that_is_left_and_no_card() {
        let (day, c, now) = at(31, 9380 * MB, 180 * MB);
        let t = today(day, &c, now).unwrap();
        assert_eq!(t.title, "440 MB left today");
        assert_eq!(t.line, "Last day. This is all that is left of your limit.");
        assert_eq!(card(day, &c, now), None);
    }

    #[test]
    fn without_a_limit_or_past_it_there_is_no_day() {
        let (day, mut c, now) = at(23, 3200 * MB, 45 * MB);
        assert_eq!(
            today(
                Day {
                    allowance: None,
                    ..day
                },
                &c,
                now
            ),
            None
        );
        c.phase = Phase::Cut;
        assert_eq!(today(day, &c, now), None);
    }

    #[test]
    fn the_card_first_keeps_the_next_days_then_lowers_them() {
        let (day, c, now) = at(23, 3200 * MB, 756 * MB);
        let (title, line) = card(day, &c, now).unwrap();
        assert_eq!(title, "You passed today's 756 MB");
        assert_eq!(
            line,
            "Mobile data stays on. The next 8 days still have 756 MB each. What you use from now comes off them."
        );
        let (day, c, now) = at(23, 3200 * MB, 900 * MB);
        assert_eq!(
            card(day, &c, now).unwrap().1,
            "Mobile data stays on. The next 8 days have 738 MB each."
        );
    }
}
