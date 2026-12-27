//! The data usage notifier's cards, as the picked design words them, and
//! how the one card follows divergence. Pure, so Settings' tests cover it;
//! src/bin/data-usage-notifier.rs takes this file as it is.
//!
//! The warning and the limit are one notification, replaced in place: after
//! "Add 1 GB" or "Turn on anyway", or after data comes back on some other
//! way, the card says "Mobile data on", so the shade never shows a stale
//! "off". It says "Mobile data off" only when divergence's `LimitReached`
//! says the link went down (`cut`).

use denial_look::words::{fill, tr};

use super::pace::{self, Cycle, Phase};

/// The card on show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// At the warning.
    Warning,
    /// The limit took mobile data down.
    Cut,
    /// The limit was reached and mobile data is still on.
    Still,
    /// The limit was raised past the total: data on again.
    Added,
    /// "Turn on anyway": no limit until the cycle ends.
    Anyway,
}

impl Card {
    /// The name it is kept under once cleared.
    pub fn key(self) -> &'static str {
        match self {
            Card::Warning => "warning",
            Card::Cut => "cut",
            Card::Still => "still",
            Card::Added => "added",
            Card::Anyway => "anyway",
        }
    }

    /// The card a phase calls for at login, when divergence is already
    /// past a threshold.
    pub fn at_start(phase: Phase) -> Option<Card> {
        match phase {
            Phase::Warning => Some(Card::Warning),
            Phase::Cut => Some(Card::Cut),
            Phase::Reached => Some(Card::Still),
            Phase::Ok | Phase::Overridden => None,
        }
    }
}

/// What the card does when divergence's `State` becomes `phase`, with
/// `limit` the limit now (0 for none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    Keep,
    Close,
    Become(Card),
}

pub fn follow(card: Card, phase: Phase, limit: u64) -> Follow {
    match (card, phase) {
        // "Mobile data on" cards say what no longer holds: the cycle is no
        // longer overridden, or the limit they name is gone.
        (Card::Anyway, Phase::Ok | Phase::Warning) => Follow::Close,
        (Card::Added, _) if limit == 0 => Follow::Close,
        // Back on below the limit: raised in Settings, or Add 1 GB.
        (Card::Cut | Card::Still, Phase::Ok | Phase::Warning) => Follow::Become(Card::Added),
        // Turned on from the card, the tile or Settings.
        (Card::Cut | Card::Still, Phase::Overridden) => Follow::Become(Card::Anyway),
        // Turned off by the user after the limit: nothing left to say.
        (Card::Still, Phase::Cut) => Follow::Close,
        // The warning was raised or removed.
        (Card::Warning, Phase::Ok) => Follow::Close,
        _ => Follow::Keep,
    }
}

/// One card's words and actions: each action's key and label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub icon: &'static str,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(&'static str, &'static str)>,
}

const ON: &str = "network-cellular-signal-excellent-symbolic";
const OFF: &str = "network-cellular-offline-symbolic";

pub fn note(card: Card, c: &Cycle, now: i64) -> Note {
    let cross = c.pace(now).cross.map(pace::day);
    let see = vec![("usage", "See usage")];
    let (icon, summary, body, actions) = match card {
        Card::Warning => {
            let summary = if c.limit > 0 {
                fill(
                    "You've used {warning} of {limit}",
                    &[
                        ("warning", &pace::amount(c.warning)),
                        ("limit", &pace::amount(c.limit)),
                    ],
                )
            } else {
                fill(
                    "You've used {warning}",
                    &[("warning", &pace::amount(c.warning))],
                )
            };
            let body = match (&cross, c.limit) {
                (Some(day), _) => fill(
                    "At this pace, mobile data turns off around {date}.",
                    &[("date", day)],
                ),
                (None, 0) => fill(
                    "This cycle starts over {date}.",
                    &[("date", &pace::day(c.end))],
                ),
                (None, limit) => pace::fill_amount("Mobile data turns off at {limit}.", limit),
            };
            (ON, summary, body, see)
        }
        Card::Cut => (
            OFF,
            tr("Mobile data off").to_owned(),
            pace::fill_amount(
                "You reached your {limit} limit. Wi\u{2011}Fi and texts still work.",
                c.limit,
            ),
            vec![("add", "Add 1 GB"), ("anyway", "Turn on anyway")],
        ),
        Card::Still => (
            ON,
            tr("Limit reached").to_owned(),
            fill(
                "You've used {used}. Mobile data is still on, because the phone could not turn it off.",
                &[("used", &pace::amount(c.total))],
            ),
            vec![("off", "Turn off")],
        ),
        Card::Added => {
            let mut body = pace::fill_amount("Your limit is now {limit}.", c.limit);
            if let Some(day) = &cross {
                body = format!(
                    "{body} {}",
                    fill(
                        "At this pace, data turns off again around {date}.",
                        &[("date", day)]
                    )
                );
            }
            (ON, tr("Mobile data on").to_owned(), body, see)
        }
        Card::Anyway => (
            ON,
            tr("Mobile data on").to_owned(),
            fill(
                "No limit until {date}. Data stays on however much you use.",
                &[("date", &pace::day(c.end))],
            ),
            vec![("add", "Add 1 GB")],
        ),
    };
    Note {
        icon,
        summary,
        body,
        actions,
    }
}

#[cfg(test)]
mod tests {
    use super::pace::{DAY, GB};
    use super::*;

    fn utc() {
        // SAFETY: every test sets the same value before reading local time.
        unsafe { std::env::set_var("TZ", "UTC") };
    }

    /// 1970-01-01 to 1970-02-01; ten days counted, `total` spread over them.
    fn cycle(total: u64, limit: u64, phase: Phase) -> Cycle {
        Cycle {
            start: 0,
            end: 31 * DAY,
            total,
            counted: total,
            warning: 8 * GB,
            limit,
            phase,
            days: (0..10).map(|i| (i * DAY, total / 10)).collect(),
        }
    }

    #[test]
    fn the_warning_says_when_data_turns_off() {
        utc();
        let n = note(
            Card::Warning,
            &cycle(8 * GB, 10 * GB, Phase::Warning),
            10 * DAY,
        );
        assert_eq!(n.summary, "You've used 8 GB of 10 GB");
        // 0.8 GB a day: 2 GB more on day 12.5.
        assert_eq!(n.body, "At this pace, mobile data turns off around Jan 13.");
        assert_eq!(n.actions, vec![("usage", "See usage")]);
        let early = note(Card::Warning, &cycle(8 * GB, 10 * GB, Phase::Warning), DAY);
        assert_eq!(early.body, "Mobile data turns off at 10 GB.");
    }

    #[test]
    fn mobile_data_off_offers_more_or_no_limit() {
        utc();
        let n = note(Card::Cut, &cycle(10 * GB, 10 * GB, Phase::Cut), 10 * DAY);
        assert_eq!(n.summary, "Mobile data off");
        assert_eq!(
            n.body,
            "You reached your 10 GB limit. Wi\u{2011}Fi and texts still work."
        );
        assert_eq!(
            n.actions,
            vec![("add", "Add 1 GB"), ("anyway", "Turn on anyway")]
        );
        assert_eq!(n.icon, OFF);
        let still = note(
            Card::Still,
            &cycle(10 * GB, 10 * GB, Phase::Reached),
            10 * DAY,
        );
        assert_eq!(still.summary, "Limit reached");
        assert_eq!(still.actions, vec![("off", "Turn off")]);
        assert_ne!(still.icon, OFF);
    }

    #[test]
    fn after_an_action_the_card_says_data_is_on() {
        utc();
        let added = note(Card::Added, &cycle(10 * GB, 11 * GB, Phase::Ok), 10 * DAY);
        assert_eq!(
            added.body,
            "Your limit is now 11 GB. At this pace, data turns off again around Jan 12."
        );
        let anyway = note(
            Card::Anyway,
            &cycle(10 * GB, 10 * GB, Phase::Overridden),
            10 * DAY,
        );
        assert_eq!(anyway.summary, "Mobile data on");
        assert_eq!(
            anyway.body,
            "No limit until Feb 1. Data stays on however much you use."
        );
        assert_eq!(anyway.actions, vec![("add", "Add 1 GB")]);
    }

    #[test]
    fn a_mobile_data_on_card_closes_once_it_no_longer_holds() {
        // The limit removed while overridden: no "no limit until" any more.
        assert_eq!(follow(Card::Anyway, Phase::Ok, 0), Follow::Close);
        assert_eq!(follow(Card::Anyway, Phase::Warning, 10), Follow::Close);
        // The limit "now 11 GB" removed.
        assert_eq!(follow(Card::Added, Phase::Ok, 0), Follow::Close);
    }

    #[test]
    fn the_card_follows_the_state() {
        assert_eq!(
            follow(Card::Cut, Phase::Ok, 10),
            Follow::Become(Card::Added)
        );
        assert_eq!(
            follow(Card::Cut, Phase::Overridden, 10),
            Follow::Become(Card::Anyway)
        );
        assert_eq!(
            follow(Card::Still, Phase::Overridden, 10),
            Follow::Become(Card::Anyway)
        );
        assert_eq!(follow(Card::Still, Phase::Cut, 10), Follow::Close);
        assert_eq!(follow(Card::Warning, Phase::Ok, 10), Follow::Close);
        assert_eq!(follow(Card::Warning, Phase::Cut, 10), Follow::Keep);
        assert_eq!(follow(Card::Anyway, Phase::Overridden, 10), Follow::Keep);
        assert_eq!(follow(Card::Added, Phase::Ok, 10), Follow::Keep);
        assert_eq!(follow(Card::Added, Phase::Cut, 10), Follow::Keep);
        assert_eq!(Card::at_start(Phase::Cut), Some(Card::Cut));
        assert_eq!(Card::at_start(Phase::Reached), Some(Card::Still));
        assert_eq!(Card::at_start(Phase::Overridden), None);
        assert_eq!(Card::Cut.key(), "cut");
    }
}
