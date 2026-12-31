//! The cards beside the warning and limit card: one for each app that
//! reached its own limit, and the day's, once a day, when the day's safe
//! amount is passed. The service and divergence each say when, once; this
//! only posts, keeps a card true while it shows, and does what its answers
//! say.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use denial_look::words::tr;
use futures_lite::{Stream, StreamExt, stream};
use zbus::Connection;

use super::apps::{self, App, State};
use super::bus::Read;
use super::day;
use super::pace::{self, MB};
use super::policy::{self, Link};
use super::{Cleared, NotificationsProxy, SettingsProxy};
use super::{close, now, open_page, send};

/// Settings' page of apps; an app's id after it opens its sheet.
const APPS_PAGE: &str = "data-apps";
/// The day card's key among the cards an earlier run left.
const DAY: &str = "day";
/// The icon of a card whose app has none, and of the day's.
const OFF: &str = "network-cellular-offline-symbolic";
const ON: &str = "network-cellular-signal-excellent-symbolic";
/// Changes of the apps are read at most this often.
const SETTLE: Duration = Duration::from_secs(1);

pub struct Beside {
    link: Link,
    /// The app cards on show, by the app's id.
    apps: HashMap<String, u32>,
    /// Some app's card shows, so what the service reports is read.
    watching: Rc<Cell<bool>>,
    day: Option<DayCard>,
}

struct DayCard {
    id: u32,
    /// The day it is about.
    day: i64,
    /// What it says the next days have.
    each: u64,
}

impl Beside {
    pub fn new(system: &Connection) -> Self {
        Self {
            link: Link::new(system.clone()),
            apps: HashMap::new(),
            watching: Rc::default(),
            day: None,
        }
    }

    /// Each app that reaches its limit, by its id.
    pub async fn limits(&self) -> zbus::Result<impl Stream<Item = Option<String>> + use<>> {
        let signals = self.link.signals(Some(policy::LIMIT_REACHED)).await?;
        Ok(signals.map(|m| m.ok()?.body().deserialize().ok()))
    }

    /// The apps as they are after each change, while an app's card shows.
    pub async fn changes(&self) -> zbus::Result<impl Stream<Item = Option<Vec<App>>> + use<>> {
        let signals = self.link.signals(None).await?;
        let state = (signals, self.link.clone(), self.watching.clone());
        Ok(stream::unfold(
            state,
            |(mut signals, link, watching)| async move {
                signals.next().await?.ok();
                let apps = if watching.get() {
                    async_io::Timer::after(SETTLE).await;
                    let apps = link.apps().await.ok();
                    policy::drain(&mut signals).await;
                    apps
                } else {
                    None
                };
                Some((apps, (signals, link, watching)))
            },
        ))
    }

    /// At login: the cards of the apps at their limit, unless cleared this
    /// cycle, in the place of those an earlier run left; what else it left
    /// closes.
    pub async fn at_login(
        &mut self,
        notifications: &NotificationsProxy<'_>,
        cleared: &Cleared,
        mut left: HashMap<String, u32>,
        cycle: Option<(i64, i64)>,
    ) {
        let cycle = apps::cycle(cycle, now());
        for app in self.link.apps().await.unwrap_or_default() {
            if app.state != State::Limit || cleared.has(&cleared_key(&app.id, cycle.0)) {
                continue;
            }
            if let Some(id) = left.remove(&app.id) {
                self.apps.insert(app.id.clone(), id);
            }
            self.post_app(notifications, &app, cycle.1).await;
        }
        for id in left.into_values() {
            close(notifications, id).await;
        }
    }

    pub async fn limit_reached(
        &mut self,
        notifications: &NotificationsProxy<'_>,
        id: &str,
        cycle: Option<(i64, i64)>,
    ) {
        let end = apps::cycle(cycle, now()).1;
        let apps = self.link.apps().await.unwrap_or_default();
        if let Some(app) = apps.iter().find(|app| app.id == id) {
            self.post_app(notifications, app, end).await;
        }
    }

    async fn post_app(&mut self, notifications: &NotificationsProxy<'_>, app: &App, end: i64) {
        let entry = super::desktop::find(&app.id);
        let name = entry.as_ref().map_or_else(
            || app.id.trim_end_matches(".desktop").to_owned(),
            |entry| entry.name.clone(),
        );
        let icon = entry
            .and_then(|entry| entry.icon)
            .map_or_else(|| OFF.to_owned(), |icon| icon.display().to_string());
        let card = apps::limit_card(app, &name, end);
        let actions = [
            ("default", tr("Change limit")),
            (card.actions[0].0, card.actions[0].1.as_str()),
            (card.actions[1].0, card.actions[1].1.as_str()),
        ];
        let old = self.apps.get(&app.id).copied();
        let sent = send(
            notifications,
            old,
            &icon,
            &card.summary,
            &card.body,
            &actions,
            false,
        )
        .await;
        if let Some(id) = sent {
            self.apps.insert(app.id.clone(), id);
            self.watching.set(true);
        }
    }

    /// Closes the cards of apps no longer at their limit: raised, lifted or
    /// removed in Settings, or a new cycle.
    pub async fn follow_apps(&mut self, notifications: &NotificationsProxy<'_>, apps: &[App]) {
        let at_limit = |id: &str| {
            apps.iter()
                .any(|app| app.id == id && app.state == State::Limit)
        };
        let over: Vec<String> = self
            .apps
            .keys()
            .filter(|id| !at_limit(id))
            .cloned()
            .collect();
        for app in over {
            self.close_app(notifications, &app).await;
        }
    }

    async fn close_app(&mut self, notifications: &NotificationsProxy<'_>, app: &str) {
        if let Some(id) = self.apps.remove(app) {
            close(notifications, id).await;
        }
        self.watching.set(!self.apps.is_empty());
    }

    /// The day's amount was passed.
    pub async fn day_passed(&mut self, notifications: &NotificationsProxy<'_>, read: &Read) {
        let now = now();
        let Some((title, body)) = day::card(read.day, &read.cycle, now) else {
            return;
        };
        let actions = [("default", tr("See usage")), ("usage", tr("See usage"))];
        let old = self.day.as_ref().map(|card| card.id);
        if let Some(id) = send(
            notifications,
            old,
            ON,
            &title,
            &body,
            &actions,
            old.is_some(),
        )
        .await
        {
            self.day = Some(DayCard {
                id,
                day: pace::day_start(now),
                each: day::next(&read.cycle, now).1,
            });
        }
    }

    pub fn shows_day(&self) -> bool {
        self.day.is_some()
    }

    /// Keeps the day's card true: its number goes down in steps of a
    /// fiftieth of the day's amount, and it closes with the day, or once
    /// the day has no amount or is no longer passed.
    pub async fn follow_day(&mut self, notifications: &NotificationsProxy<'_>, read: &Read) {
        let Some(card) = &self.day else { return };
        let now = now();
        let passed = read
            .day
            .allowance
            .filter(|&whole| read.day.used > whole && read.cycle.phase.armed());
        match passed {
            Some(whole) if card.day == pace::day_start(now) => {
                let each = day::next(&read.cycle, now).1;
                if card.each.abs_diff(each) >= (whole / 50).max(MB) {
                    self.day_passed(notifications, read).await;
                }
            }
            _ => {
                if let Some(card) = self.day.take() {
                    close(notifications, card.id).await;
                }
            }
        }
    }

    /// An action of one of these cards; false when `id` is not one.
    pub async fn invoked(
        &mut self,
        notifications: &NotificationsProxy<'_>,
        settings: &SettingsProxy<'_>,
        id: u32,
        action: &str,
        token: Option<String>,
    ) -> bool {
        if self.day.as_ref().is_some_and(|card| card.id == id) {
            open_page(settings, super::PAGE, token).await;
            self.day = None;
            close(notifications, id).await;
            return true;
        }
        let Some(app) = self.app_of(id) else {
            return false;
        };
        match action {
            apps::LIFT => {
                if let Err(error) = self.link.lift_limit(&app).await {
                    eprintln!("data-usage-notifier: lifting the limit of {app}: {error}");
                    return true;
                }
            }
            "default" | apps::CHANGE => {
                open_page(settings, &format!("{APPS_PAGE}:{app}"), token).await;
            }
            _ => return true,
        }
        self.close_app(notifications, &app).await;
        true
    }

    /// A card went; one the user cleared stays away this cycle.
    pub fn closed(&mut self, id: u32, by_user: bool, cleared: &mut Cleared) {
        if self.day.take_if(|card| card.id == id).is_some() {
            return;
        }
        let Some(app) = self.app_of(id) else { return };
        self.apps.remove(&app);
        self.watching.set(!self.apps.is_empty());
        if by_user {
            let start = apps::cycle(Some(cleared.span), now()).0;
            cleared.add(&cleared_key(&app, start));
        }
    }

    fn app_of(&self, id: u32) -> Option<String> {
        self.apps
            .iter()
            .find(|(_, each)| **each == id)
            .map(|(app, _)| app.clone())
    }

    /// The cards on show, for the next run.
    pub fn shown(&self) -> HashMap<String, u32> {
        let day = self.day.iter().map(|card| (DAY.to_owned(), card.id));
        let apps = self.apps.iter().map(|(app, &id)| (app.clone(), id));
        apps.chain(day).collect()
    }
}

/// What a cleared card is kept under: the app, in the cycle from `start`.
fn cleared_key(app: &str, start: i64) -> String {
    format!("app:{app}:{start}")
}
