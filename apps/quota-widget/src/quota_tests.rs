//! Forgerie's `quotaData.test.ts`, for the rules ported here.

use super::*;

const NOW: &str = "2026-09-22T00:00:00Z";

fn at(instant: &str) -> Timestamp {
    instant.parse().unwrap()
}

fn after(now: Timestamp, hours: f64) -> Timestamp {
    Timestamp::from_millisecond(now.as_millisecond() + (hours * HOUR as f64) as i64).unwrap()
}

fn window(id: &str, remaining: f64, resets_at: Option<Timestamp>, length: Option<f64>) -> Window {
    Window {
        id: id.to_owned(),
        name: id.to_owned(),
        remaining_percent: remaining,
        resets_at,
        remaining_amount: None,
        length_seconds: length,
    }
}

fn week(remaining: f64, resets_at: Timestamp) -> Window {
    window("seven_day", remaining, Some(resets_at), Some(604_800.0))
}

fn reading(change: impl FnOnce(&mut serde_json::Value)) -> Option<Reading> {
    let mut body = serde_json::json!({
        "version": 1, "updatedAt": "2026-08-15T02:15:09Z",
        "providers": [{ "id": "claude", "name": "Claude", "accounts": [{
            "email": "person@example.com", "available": true, "selected": true, "priority": 100,
            "windows": [
                { "id": "five_hour", "name": "Five-hour", "usedPercent": 25, "remainingPercent": 75, "resetsAt": "2026-08-15T02:30:00Z" },
                { "id": "seven_day", "name": "Seven-day", "usedPercent": 84, "remainingPercent": 16, "resetsAt": null },
            ],
        }] }],
    });
    change(&mut body);
    Reading::parse(&body.to_string())
}

#[test]
fn a_reading_outside_the_contract_is_refused() {
    assert!(reading(|_| {}).is_some());
    let window = "/providers/0/accounts/0/windows/0";
    assert!(reading(|r| r.pointer_mut(window).unwrap()["remainingPercent"] = 101.into()).is_none());
    assert!(reading(|r| r.pointer_mut(window).unwrap()["resetsAt"] = "soon".into()).is_none());
    assert!(reading(|r| r["version"] = 2.into()).is_none());
    assert!(Reading::parse("<html>").is_none());
}

#[test]
fn a_malformed_extra_is_dropped_and_the_reading_kept() {
    let account = "/providers/0/accounts/0";
    let read = reading(|r| {
        let account = r.pointer_mut(account).unwrap();
        account["resets"] = serde_json::json!({ "expiresAt": ["later"] });
        account["windows"][0]["remainingAmount"] = "lots".into();
        account["windows"][0]["lengthSeconds"] = serde_json::Value::Null;
    })
    .unwrap();
    let account = &read.providers[0].accounts[0];
    assert!(account.resets.is_none());
    assert_eq!(account.windows[0].remaining_amount, None);
    assert_eq!(account.windows[0].length_seconds, None);
}

#[test]
fn a_pin_that_waits_or_never_ends_does_not_fail_the_reading() {
    let read = reading(|r| {
        r["providers"][0]["override"] = serde_json::json!({
            "email": "person@example.com", "mode": "until_drained",
            "setAt": "2026-08-15T02:00:00Z", "expiresAt": null, "state": "resting",
            "backAt": "2026-08-15T02:30:00Z",
        });
    });
    assert!(read.is_some());
}

#[test]
fn the_router_s_live_answer_parses() {
    let read = Reading::parse(include_str!("../tests/fixtures/live.json")).unwrap();
    assert_eq!(read.providers.len(), 4);
}

#[test]
fn a_window_is_named_by_its_label_or_its_own_length() {
    let label = |id: &str, length| window(id, 50.0, None, length).label();
    assert_eq!(label("five_hour", None), "5h");
    assert_eq!(label("seven_day", None), "7d");
    assert_eq!(label("five_hour", Some(7200.0)), "2h");
    assert_eq!(label("seven_day", Some(30.0 * 86400.0)), "30d");
    assert_eq!(label("weekly_fable", Some(604_800.0)), "Fable");
    assert_eq!(label("monthly", None), "monthly");
    assert_eq!(label("five_hour", Some(5400.0)), "five_hour");
}

#[test]
fn a_balance_is_in_whole_dollars_rounded_down() {
    let written: Vec<String> = [9.617, 9.999, 42.0, 0.0, 0.004].map(dollars).into();
    assert_eq!(written, ["$9", "$9", "$42", "$0", "<$1"]);
}

#[test]
fn a_time_is_written_in_one_unit() {
    let written: Vec<String> = [45 * MINUTE, 90 * MINUTE, 38 * HOUR, 65 * HOUR, 0]
        .map(span)
        .into();
    assert_eq!(written, ["45m", "2h", "2d", "3d", "now"]);
    let written: Vec<String> = [6 * MINUTE, 60 * MINUTE, 150 * MINUTE, 24 * HOUR, 80 * HOUR]
        .map(ago)
        .into();
    assert_eq!(
        written,
        [
            "6 min ago",
            "1 hour ago",
            "2 hours ago",
            "1 day ago",
            "3 days ago"
        ]
    );
}

#[test]
fn a_reading_is_doubted_at_five_minutes() {
    let read = reading(|r| r["updatedAt"] = "2026-08-15T02:10:00Z".into()).unwrap();
    assert_eq!(read.stale_for(at("2026-08-15T02:14:59Z")), None);
    assert_eq!(read.stale_for(at("2026-08-15T02:15:00Z")), Some(5 * MINUTE));
}

#[test]
fn pace_is_the_share_of_the_window_still_to_run() {
    let now = at("2026-09-20T00:45:00Z");
    let fraction = |w: Window| w.pace_fraction(now);
    let resets = |instant| Some(at(instant));
    let half = window("five_hour", 1.0, resets("2026-09-20T03:15:00Z"), None);
    assert_eq!(fraction(half), Some(0.5));
    let fable = window(
        "weekly_fable",
        1.0,
        resets("2026-09-23T00:45:00Z"),
        Some(604_800.0),
    );
    assert_eq!(fraction(fable), Some(3.0 / 7.0));
    let unknown = window(
        "antigravity_claude",
        1.0,
        resets("2026-09-21T00:45:00Z"),
        None,
    );
    assert_eq!(fraction(unknown), None);
    assert_eq!(
        fraction(window("openrouter_credits", 1.0, None, None)),
        None
    );
    // Once the reset has passed there is no pace.
    assert_eq!(fraction(window("five_hour", 1.0, Some(now), None)), None);
}

#[test]
fn the_margin_is_the_same_on_both_sides_of_pace() {
    let now = at(NOW);
    // Half the week left, so pace is 50.
    let standing = |remaining| pool(&[&week(remaining, after(now, 84.0))], now).standing;
    let pace = 50.0;
    assert_eq!(standing(57.0), Standing::Even { pace });
    assert_eq!(standing(58.0), Standing::Loss { pace });
    assert_eq!(standing(43.0), Standing::Even { pace });
    assert_eq!(standing(42.0), Standing::Dry { pace });
    assert_eq!(standing(0.0), Standing::Drained { pace });
}

#[test]
fn a_window_that_just_reset_is_not_dry() {
    let now = at("2026-09-22T22:30:00Z");
    let standing = pool(&[&week(99.0, at("2026-09-29T22:29:00Z"))], now).standing;
    assert!(matches!(standing, Standing::Even { .. }));
}

#[test]
fn two_full_accounts_that_reset_together_lose_one_of_them() {
    let now = at("2026-10-28T18:15:27Z");
    let full = week(100.0, after(now, 168.0));
    let read = pool(&[&full, &full], now);
    assert_eq!(read.remaining, 100.0);
    assert_eq!(read.standing, Standing::Loss { pace: 50.0 });
    assert!((read.lost - 100.0).abs() < 1e-6);
    assert!((read.rate.unwrap() - 2.0).abs() < 1e-6);
}

#[test]
fn an_empty_account_does_not_cancel_a_full_one_that_resets_first() {
    let now = at("2026-10-28T18:15:27Z");
    let soon = at("2026-10-30T08:00:00Z");
    let read = pool(
        &[&week(2.0, at("2026-10-31T14:00:00Z")), &week(59.0, soon)],
        now,
    );
    assert_eq!(read.remaining, 30.5);
    let Standing::Loss { pace } = read.standing else {
        panic!("{:?}", read.standing);
    };
    assert!((pace - 12.235).abs() < 0.05, "{pace}");
    assert!((read.lost - 36.5).abs() < 0.5);
    assert_eq!((read.lost_at, read.soonest), (Some(soon), Some(soon)));
    assert!((read.rate.unwrap() - 2.63).abs() < 0.05);
}

#[test]
fn accounts_spread_over_the_week_lose_nothing() {
    let now = at("2026-10-28T18:15:27Z");
    let (first, second) = (week(50.0, after(now, 84.0)), week(50.0, after(now, 168.0)));
    let read = pool(&[&first, &second], now);
    assert!(read.lost < 1e-6);
    assert!(matches!(read.standing, Standing::Even { .. }));
}

#[test]
fn a_pool_is_dry_only_when_it_empties_before_the_first_refill() {
    let now = at("2026-10-28T18:15:27Z");
    let (empty, little) = (week(0.0, after(now, 84.0)), week(5.0, after(now, 84.0)));
    let read = pool(&[&empty, &little], now);
    assert_eq!(read.standing, Standing::Dry { pace: 25.0 });
    assert_eq!(read.lost, 0.0);
    // A little left, but the other account refills in an hour.
    let (soon, empty) = (week(1.0, after(now, 1.0)), week(0.0, after(now, 120.0)));
    assert!(matches!(
        pool(&[&soon, &empty], now).standing,
        Standing::Even { .. }
    ));
}

#[test]
fn one_account_without_a_pace_leaves_the_pool_without_one() {
    let now = at("2026-10-28T18:15:27Z");
    let timeless = window("seven_day", 100.0, None, Some(604_800.0));
    let read = pool(&[&week(100.0, after(now, 10.0)), &timeless], now);
    assert_eq!(read.standing, Standing::Unpaced);
}
