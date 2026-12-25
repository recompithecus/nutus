use super::*;

const EXAMPLE: &str = include_str!("example.json");
const LIVE: &str = include_str!("../tests/fixtures/live.json");
/// When the example and the live reading were taken, and a little after.
const NOW: &str = "2026-10-09T04:45:00Z";
const LIVE_NOW: &str = "2026-12-25T16:25:00Z";

fn board(body: &str, now: &str) -> Board {
    Board::new(&Reading::parse(body).unwrap(), now.parse().unwrap())
}

/// The example with one provider's accounts changed.
fn changed(provider: &str, change: impl Fn(&mut Vec<serde_json::Value>)) -> Board {
    let mut body: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    for entry in body["providers"].as_array_mut().unwrap() {
        if entry["id"] == provider {
            change(entry["accounts"].as_array_mut().unwrap());
        }
    }
    board(&body.to_string(), NOW)
}

fn rows(service: &Service) -> Vec<(&str, u8, &str, Tone)> {
    service
        .lanes
        .iter()
        .map(|lane| (&*lane.label, lane.remaining, &*lane.clock, lane.tone))
        .collect()
}

#[test]
fn the_example_reads_as_the_agreed_picture() {
    let board = board(EXAMPLE, NOW);
    let [claude, codex] = &board.services[..] else {
        panic!("{:?}", board.services);
    };
    assert_eq!(
        rows(claude),
        [
            ("5h", 73, "3h", Tone::Warning),
            ("7d", 59, "7d", Tone::Warning),
            ("Fable", 55, "1d", Tone::Warning)
        ]
    );
    assert_eq!((claude.refills, claude.tint), (1, Tint::Refill));
    assert_eq!(rows(codex), [("7d", 81, "7d", Tone::Warning)]);
    assert_eq!((codex.refills, codex.tint), (2, Tint::Soon));
    assert_eq!(claude.main_lane().unwrap().remaining, 59);
    assert_eq!(board.refills(), 3);
    let credit = board.credit.unwrap();
    assert_eq!((&*credit.amount, credit.tone), ("$7", Tone::Plain));
    let gemini = board.gemini.unwrap();
    assert_eq!(gemini.answering, [true, false]);
    assert_eq!(gemini.back, "19h");
}

#[test]
fn the_live_reading_counts_a_spent_account_s_refills() {
    let board = board(LIVE, LIVE_NOW);
    let [claude, codex] = &board.services[..] else {
        panic!("{:?}", board.services);
    };
    // One Claude account serves; the spent one holds both refills.
    assert_eq!(
        rows(claude),
        [
            ("7d", 71, "7d", Tone::Bad),
            ("Fable", 100, "7d", Tone::Plain)
        ]
    );
    assert_eq!((claude.refills, claude.tint), (2, Tint::Refill));
    assert_eq!(rows(codex), [("7d", 5, "1d", Tone::Bad)]);
    assert_eq!((codex.refills, codex.tint), (1, Tint::Soon));
    let credit = board.credit.unwrap();
    assert_eq!((&*credit.amount, credit.tone), ("<$1", Tone::Warning));
    // No Antigravity account is in service.
    assert_eq!(board.gemini, None);
}

#[test]
fn a_service_with_every_account_spent_shows_the_one_back_first() {
    let board = changed("codex", |accounts| {
        for account in accounts.iter_mut() {
            account["available"] = false.into();
        }
        for account in &mut accounts[..2] {
            account["windows"][0]["remainingPercent"] = 0.into();
        }
    });
    let codex = &board.services[1];
    assert_eq!(rows(codex), [("7d", 0, "5d", Tone::Bad)]);
    // Its refills still count.
    assert_eq!(codex.refills, 2);
}

#[test]
fn accounts_out_of_service_with_quota_left_say_nothing() {
    let board = changed("codex", |accounts| {
        for account in accounts {
            account["available"] = false.into();
        }
    });
    assert_eq!(board.services[1].lanes, []);
}

#[test]
fn a_lapsed_refill_is_not_counted() {
    let board = changed("codex", |accounts| {
        accounts[0]["resets"]["expiresAt"] =
            serde_json::json!(["2026-10-09T04:00:00Z", "2026-10-29T18:51:16Z"]);
    });
    let codex = &board.services[1];
    assert_eq!((codex.refills, codex.tint), (1, Tint::Refill));
}

#[test]
fn a_service_the_router_does_not_list_has_no_row() {
    let empty = r#"{"version":1,"updatedAt":"2026-10-09T04:44:12Z","providers":[]}"#;
    let board = board(empty, NOW);
    assert!(board.services.is_empty() && board.credit.is_none() && board.gemini.is_none());
}

#[test]
fn an_old_reading_says_its_age_and_what_keeps_a_new_one_away() {
    let reading = Reading::parse(EXAMPLE).unwrap();
    let at = |now: &str| now.parse::<Timestamp>().unwrap();
    let old = |trouble, now| match Face::new(Some(&reading), trouble, at(now)) {
        Some(Face::Quota { old, .. }) => old,
        other => panic!("{other:?}"),
    };
    // One missed poll is no news while the reading is fresh.
    assert_eq!(old(Some(Trouble::Unreachable), NOW), None);
    let later = old(Some(Trouble::Unreachable), "2026-10-09T04:56:30Z").unwrap();
    assert_eq!(later.age, "12 min ago");
    assert_eq!(later.trouble, Some(Trouble::Unreachable));
    assert_eq!(
        old(None, "2026-10-09T07:00:00Z").unwrap().age,
        "2 hours ago"
    );
}

#[test]
fn without_a_reading_only_a_failure_is_shown() {
    let now = NOW.parse().unwrap();
    assert_eq!(Face::new(None, None, now), None);
    assert_eq!(
        Face::new(None, Some(Trouble::Unreachable), now),
        Some(Face::Trouble(Trouble::Unreachable))
    );
}
