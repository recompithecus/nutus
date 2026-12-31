//! One cycle, Dec 1 to Jan 1, seen on Dec 23 2026 at 14:00: 3.2 GB used, a
//! 10 GB limit and a warning at 8 GB.

use super::*;

/// The MB of each day, Dec 1 to Dec 23, 3,200 in all.
const DAYS: [u64; 23] = [
    96, 120, 88, 142, 210, 260, 131, 99, 118, 144, 102, 186, 240, 175, 87, 110, 95, 132, 168, 121,
    64, 158, 154,
];

fn utc() {
    // SAFETY: every test sets the same value before reading local time.
    unsafe { std::env::set_var("TZ", "UTC") };
}

/// Unix seconds of a UTC date (days from civil, Howard Hinnant).
fn at(y: i64, m: i64, d: i64, hour: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * DAY + hour * 3600
}

fn cycle(scale: f64, today: usize, limit: u64, phase: Phase) -> Cycle {
    let start = at(2026, 12, 1, 0);
    let days: Vec<(i64, u64)> = DAYS[..today]
        .iter()
        .enumerate()
        .map(|(i, &mb)| (start + i as i64 * DAY, (mb as f64 * scale) as u64 * MB))
        .collect();
    let total = days.iter().map(|d| d.1).sum();
    Cycle {
        start,
        end: at(2027, 1, 1, 0),
        total,
        counted: total,
        warning: 8 * GB,
        limit,
        phase,
        days,
    }
}

fn now() -> i64 {
    at(2026, 12, 23, 14)
}

#[test]
fn on_pace_for_4_4_gb_by_dec_31() {
    utc();
    let c = cycle(1.0, 23, 10 * GB, Phase::Ok);
    let lead = lead(&c, now());
    assert_eq!(lead.title, "On pace for 4.4 GB by Dec 31");
    assert_eq!(lead.line, "3.2 of 10 GB used. Starts over Jan 1.");
    assert_eq!(lead.act, None);
}

#[test]
fn at_the_warning_the_line_meets_the_limit_on_dec_29() {
    utc();
    let c = cycle(2.5, 23, 10 * GB, Phase::Warning);
    assert!(c.total.abs_diff(8 * GB) < 10 * MB, "{}", c.total);
    assert_eq!(
        lead(&c, now()).title,
        "At this pace, data turns off around Dec 29"
    );
}

#[test]
fn under_a_raised_limit_the_line_meets_it_on_dec_25() {
    utc();
    let c = cycle(3.125, 23, 11 * GB, Phase::Ok);
    let lead = lead(&c, now());
    assert_eq!(lead.title, "At this pace, data turns off around Dec 25");
    assert_eq!(lead.line, "10 of 11 GB used. Starts over Jan 1.");
}

#[test]
fn the_forecast_waits_for_three_whole_days() {
    utc();
    let c = cycle(1.0, 2, 10 * GB, Phase::Ok);
    let early = at(2026, 12, 2, 14);
    assert!(!c.pace(early).ready);
    let lead = lead(&c, early);
    assert_eq!(lead.title, "216 MB used since Dec 1");
    assert_eq!(lead.line, "The forecast starts on Dec 4. Limit 10 GB.");
    assert!(c.pace(at(2026, 12, 4, 0)).ready);
}

#[test]
fn counting_that_began_mid_cycle_waits_from_its_first_day() {
    utc();
    let mut c = cycle(1.0, 23, 10 * GB, Phase::Ok);
    c.days.drain(..21);
    c.total = c.days.iter().map(|d| d.1).sum();
    c.counted = c.total;
    let pace = c.pace(now());
    assert_eq!(pace.since, at(2026, 12, 22, 0));
    assert!(!pace.ready);
    assert_eq!(lead(&c, now()).title, "312 MB used since Dec 22");
    // A carrier's figure covers the whole cycle.
    c.total = 3200 * MB;
    assert_eq!(c.pace(now()).since, c.start);
    assert!(c.pace(now()).ready);
}

#[test]
fn a_cycle_with_nothing_counted_has_no_forecast() {
    utc();
    let c = cycle(1.0, 0, 0, Phase::Ok);
    let lead = lead(&c, now());
    assert_eq!(lead.title, "0 MB used since Dec 23");
    assert_eq!(lead.line, "The forecast starts on Dec 26.");
}

#[test]
fn past_the_limit_the_lead_offers_the_cards_action() {
    utc();
    let cut = cycle(3.125, 23, 10 * GB, Phase::Cut);
    let lead_cut = lead(&cut, now());
    assert_eq!(lead_cut.title, "Mobile data turned off at 10 GB");
    assert_eq!(lead_cut.act, Some(Act::Anyway));
    assert_eq!(Act::Anyway.label(&cut), "No limit until Jan 1");
    assert_eq!(cut.pace(now()).cross, None);
    let still = lead(
        &Cycle {
            phase: Phase::Reached,
            ..cut.clone()
        },
        now(),
    );
    assert_eq!(still.title, "Limit reached, mobile data is still on");
    assert_eq!(still.act, Some(Act::TurnOff));
    let anyway = lead(
        &Cycle {
            phase: Phase::Overridden,
            ..cut
        },
        now(),
    );
    assert_eq!(anyway.title, "No limit until Jan 1");
    assert_eq!(anyway.act, None);
}

#[test]
fn no_limit_says_only_the_use() {
    utc();
    let c = cycle(1.0, 23, 0, Phase::Ok);
    let lead = lead(&c, now());
    assert_eq!(lead.title, "On pace for 4.4 GB by Dec 31");
    assert_eq!(lead.line, "3.2 GB used. Starts over Jan 1.");
}

#[test]
fn amounts_are_short() {
    assert_eq!(amount(180 * MB), "180 MB");
    assert_eq!(amount(10 * GB), "10 GB");
    assert_eq!(amount(4_393 * MB), "4.4 GB");
    assert_eq!(amount(999_600_000), "1000 MB");
    assert_eq!(of(3_200 * MB, 10 * GB), "3.2 of 10 GB");
    assert_eq!(of(24 * MB, 30 * MB), "24 of 30 MB");
    assert_eq!(of(180 * MB, 10 * GB), "180 MB of 10 GB");
}

#[test]
fn typed_amounts_are_gb_unless_they_say_mb() {
    assert_eq!(parse_amount("8"), Some(8 * GB));
    assert_eq!(parse_amount(" 0,5 GB "), Some(GB / 2));
    assert_eq!(parse_amount("500 MB"), Some(500 * MB));
    assert_eq!(parse_amount("0"), None);
    assert_eq!(parse_amount("lots"), None);
}

#[test]
fn states_parse_as_divergence_names_them() {
    for (name, phase) in [
        ("ok", Phase::Ok),
        ("warning", Phase::Warning),
        ("reached", Phase::Reached),
        ("cut", Phase::Cut),
        ("overridden", Phase::Overridden),
        ("", Phase::Ok),
    ] {
        assert_eq!(Phase::parse(name), phase);
    }
}

#[test]
fn months_name_the_cycle_by_its_middle() {
    utc();
    assert_eq!(month(at(2026, 11, 1, 0), at(2026, 12, 1, 0)), "November");
    // A cycle from the 15th is named by the month it mostly falls in.
    assert_eq!(month(at(2026, 10, 15, 0), at(2026, 11, 15, 0)), "October");
}
