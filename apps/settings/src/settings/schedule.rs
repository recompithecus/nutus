//! Display's Schedule row: the Dark mode plugin's schedule under
//! Appearance, its live state under its title ("Dark until sunrise, 7:12
//! AM"), and a tap opens the plugin's own page. It shows only while that
//! page exists: the plugin is built into the desktop.

use std::time::Duration;

use denial_look::words::fill;
use gpui::{Context, Div, SharedString, Stateful, Task, prelude::*};
use zbus::zvariant::OwnedValue;

use super::{Layer, Screen, Settings};
use crate::clock;

/// The Dark mode plugin's page, and its schedule option.
const PAGE: &str = "dark_mode.settings";
const OPTION: &str = "dark_mode.schedule";
/// The plugin's schedule service on the session bus.
const SERVICE: &str = "io.github.simonwjackson.DarkMode";
const PATH: &str = "/io/github/simonwjackson/DarkMode";
/// How often the service is read while Display shows: its next change
/// moves at sunrise and sunset.
const READ: Duration = Duration::from_secs(30);

/// What the schedule service says: when the look next changes, and why.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Next {
    /// Seconds since the epoch; 0 when nothing changes it.
    at: i64,
    /// `sunrise`, `sunset`, or a fixed time.
    kind: String,
}

#[derive(Default)]
pub(super) struct Schedule {
    next: Option<Next>,
    following: Option<Task<()>>,
}

impl Settings {
    /// Reads the schedule service while Display shows.
    pub(super) fn follow_schedule(&mut self, cx: &mut Context<Self>) {
        if !self.screen.shows_panel() {
            self.schedule.following = None;
            return;
        }
        if self.schedule.following.is_some() {
            return;
        }
        self.schedule.following = Some(cx.spawn(async move |this, cx| {
            loop {
                let next = read_next().await;
                let taken = this.update(cx, |view, cx| {
                    if view.schedule.next != next {
                        view.schedule.next = next;
                        cx.notify();
                    }
                });
                if taken.is_err() {
                    return;
                }
                cx.background_executor().timer(READ).await;
            }
        }));
    }

    /// The Schedule row, while the plugin's page exists.
    pub(super) fn schedule_row(
        &self,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let value = self.plugin_choice_label(PAGE, OPTION)?;
        let row = self
            .row(
                "display.schedule",
                None,
                "Schedule",
                self.schedule_state(),
                (false, true),
            )
            .child(self.value(value))
            .child(self.chevron());
        Some(self.live(row, layer.live(), cx, |this, window, cx| {
            this.open(Screen::PluginOptions { page: PAGE.into(), part: None }, window, cx)
        }))
    }

    /// "Dark until sunrise, 7:12 AM": the look now and until when.
    fn schedule_state(&self) -> Option<SharedString> {
        let next = self.schedule.next.as_ref().filter(|next| next.at > 0)?;
        let look = match self.look.appearance {
            denial_look::Appearance::Dark => "Dark",
            denial_look::Appearance::Light => "Light",
        };
        let twenty_four = crate::catalog::find("time.24").is_some_and(|item| self.on(item));
        let time = clock::time_text(&clock::local(next.at as libc::time_t), twenty_four);
        let words = match next.kind.as_str() {
            "sunrise" => "{look} until sunrise, {time}",
            "sunset" => "{look} until sunset, {time}",
            _ => "{look} until {time}",
        };
        Some(fill(words, &[("look", look), ("time", &time)]).into())
    }
}

/// The service's next change; None when no service answers.
async fn read_next() -> Option<Next> {
    let bus = zbus::Connection::session().await.ok()?;
    let proxy = zbus::Proxy::new(&bus, SERVICE, PATH, SERVICE).await.ok()?;
    let at: i64 = proxy
        .get_property::<OwnedValue>("NextChange")
        .await
        .ok()
        .and_then(|value| i64::try_from(value).ok())
        .unwrap_or(0);
    let kind: String = proxy.get_property("NextKind").await.ok()?;
    Some(Next { at, kind })
}
