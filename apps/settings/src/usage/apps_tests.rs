use super::*;

fn app(id: &str, used: u64) -> App {
    App {
        front: used * MB,
        ..App::new(id)
    }
}

fn utc() {
    // SAFETY: every test sets the same value before reading local time.
    unsafe { std::env::set_var("TZ", "UTC") };
}

/// 2027-01-01 00:00 UTC.
const JAN_1: i64 = 1_798_761_600;

#[test]
fn the_most_data_comes_first_then_the_rest_by_name() {
    let mut apps = [
        app("maps", 0),
        app("signal", 210),
        app("Fractal", 0),
        app("firefox", 1120),
        App {
            back: 520 * MB,
            ..app(ANDROID, 360)
        },
    ];
    sort(&mut apps, |a| a, |a| &a.id);
    let order: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(order, ["firefox", ANDROID, "signal", "Fractal", "maps"]);
}

#[test]
fn each_state_has_its_words() {
    utc();
    let base = app("a", 500);
    let line = |app: App, saver| app.line(saver, JAN_1);
    let is = |state, background, limit| App {
        state,
        background,
        limit,
        ..base.clone()
    };
    use Background::{Always, Follow, Never};
    let words = |text: &str| Some(text.to_owned());
    assert_eq!(line(is(State::Running, Follow, 0), true), None);
    assert_eq!(
        line(is(State::Saver, Follow, 0), true),
        words("Stopped now")
    );
    assert_eq!(
        line(is(State::Running, Always, 0), true),
        words("Allowed in the background")
    );
    // With Data Saver off every app is allowed: nothing to say.
    assert_eq!(line(is(State::Running, Always, 0), false), None);
    for state in [State::Running, State::Setting] {
        assert_eq!(
            line(is(state, Never, 0), false),
            words("Blocked in the background")
        );
    }
    assert_eq!(
        line(is(State::Limit, Follow, 500 * MB), true),
        words("Off, reached its 500 MB limit")
    );
    assert_eq!(
        line(is(State::Lifted, Follow, 500 * MB), false),
        words("No limit until Jan 1")
    );
    let off = App {
        mobile: false,
        ..is(State::Setting, Follow, 0)
    };
    assert_eq!(line(off, true), words("Mobile data off"));
}

#[test]
fn a_lifted_limit_shows_through_data_savers_stop() {
    let mut a = app("a", 500);
    a.limit = 500 * MB;
    a.state = State::Saver;
    assert!(a.lifted());
    a.state = State::Limit;
    assert!(!a.lifted());
    a.limit = 600 * MB;
    a.state = State::Running;
    assert!(!a.lifted());
}

#[test]
fn two_switches_make_the_one_setting() {
    assert_eq!(Background::of(true, false).wire(), 0);
    assert_eq!(Background::of(true, true).wire(), 1);
    assert_eq!(Background::of(false, false).wire(), 2);
    assert_eq!(Background::of(false, true).wire(), 2);
    for value in 0..=2 {
        let b = Background::parse(value);
        assert_eq!(b.wire(), value);
        assert_eq!(Background::of(b.allowed(), b.unrestricted()), b);
    }
}

#[test]
fn the_switchs_line_names_who_is_stopped() {
    assert_eq!(
        saver_line(false, &["A"]),
        "Off. Apps can use mobile data in the background"
    );
    assert_eq!(saver_line(true, &[]), "No app is stopped now");
    assert_eq!(saver_line(true, &["A"]), "A is stopped now");
    assert_eq!(saver_line(true, &["A", "B"]), "A and B are stopped now");
    assert_eq!(
        saver_line(true, &["A", "B", "C"]),
        "A, B and C are stopped now"
    );
    assert_eq!(
        saver_line(true, &["A", "B", "C", "D"]),
        "A, B and 2 more are stopped now"
    );
}

#[test]
fn a_limit_starts_above_the_use_and_moves_in_steps() {
    assert_eq!(app("a", 0).first_limit(), 500 * MB);
    assert_eq!(app("a", 500).first_limit(), 1000 * MB);
    assert_eq!(app("a", 2300).first_limit(), 2500 * MB);
    assert_eq!(app("a", 100).limit_reach(), 2000 * MB);
    assert_eq!(app("a", 3100).limit_reach(), 3500 * MB);
    assert_eq!(size(0), "0 MB");
    assert_eq!(size(3_000), "Under 1 MB");
    assert_eq!(limit_at(0.0, 2000 * MB), 100 * MB);
    assert_eq!(limit_at(0.5, 2000 * MB), 1000 * MB);
    assert_eq!(limit_at(2.0, 2000 * MB), 2000 * MB);
}

#[test]
fn the_card_says_until_when_and_offers_two_answers() {
    utc();
    let card = limit_card(&app("shortwave", 500), "Shortwave", JAN_1);
    assert_eq!(card.summary, "Shortwave reached its limit");
    assert_eq!(
        card.body,
        "It used 500 MB, so its mobile data is off until Jan 1. Wi\u{2011}Fi still works."
    );
    assert_eq!(card.actions[0].1, "No limit until Jan 1");
    assert_eq!(card.actions[1].1, "Change limit");
    let android = limit_card(&app(ANDROID, 500), "Android apps", JAN_1);
    assert_eq!(android.summary, "Android apps reached their limit");
}

#[test]
fn without_divergence_the_cycle_is_the_month() {
    utc();
    let now = JAN_1 - 1;
    assert_eq!(cycle(None, now), (JAN_1 - 31 * pace::DAY, JAN_1));
    assert_eq!(cycle(Some((0, 10)), now).1, JAN_1);
    assert_eq!(cycle(Some((5, JAN_1 + 5)), now), (5, JAN_1 + 5));
}
