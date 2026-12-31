//! Data usage › Apps and mobile data (`settings data-apps`): the Data Saver
//! switch, every app with the mobile data it used this cycle, and one app's
//! sheet (`settings data-apps:<desktop id>`): what it used on screen and in
//! the background, what it may use, and its own limit. All of it is the
//! per-app service's (`usage::policy`); without it neither the page nor the
//! rows that lead here are there. Android's apps are one row, as the service
//! counts them.

use std::rc::Rc;

use denial_look::words::{fill, tr};
use denial_look_gpui::{Icon, control_fill, say};
use gpui::{
    AnyElement, AsyncApp, Context, Div, ObjectFit, SharedString, Stateful, WeakEntity, div, img,
    prelude::*, px, relative,
};

use super::system::APP_ICON;
use super::{Dialog, Layer, Screen, Settings};
use crate::apps::Android;
use crate::usage::apps::{self, App, Background, State};
use crate::usage::pace;
use crate::usage::policy::{self, Link};
use crate::usage::{Refusal, policy::Policy};
use crate::{clock, droidloom};

/// The page's name for other programs, and before an app's id for its sheet.
pub(super) const PAGE: &str = "data-apps";
/// How much of the window an app's sheet may take before it scrolls.
const SHEET_SHARE: f32 = 0.9;
/// Android's own Settings.
const ANDROID_SETTINGS: &str = "com.android.settings";

/// What Settings knows of apps and mobile data.
#[derive(Default)]
pub(super) struct DataApps {
    /// None while the service does not run.
    link: Option<Link>,
    /// Heard from the service once at least.
    read: bool,
    policy: Policy,
    /// The installed apps are read, so names are known.
    named: bool,
    /// The limit under the finger, until it lets go.
    held: Option<u64>,
    /// The list, worked out when a reading arrives.
    rows: Vec<Row>,
    /// The line under the Data Saver switch.
    line: SharedString,
}

/// One app of the list.
struct Row {
    app: App,
    name: SharedString,
    icon: Option<std::path::PathBuf>,
}

impl DataApps {
    pub(super) fn runs(&self) -> bool {
        self.link.is_some()
    }

    fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.app.id == id)
    }
}

impl Settings {
    /// Follows the service for as long as the window lives.
    pub(super) async fn follow_data_apps(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(policy::follow(updates));
        while let Ok(update) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                let (link, policy) = update.unzip();
                let page = &mut view.data_apps;
                let policy = policy.unwrap_or_default();
                let changed =
                    !page.read || page.policy != policy || page.link.is_some() != link.is_some();
                page.link = link;
                page.read = true;
                if changed {
                    page.policy = policy;
                    view.restock_data_apps();
                    cx.notify();
                }
            });
            if taken.is_err() {
                return;
            }
        }
    }

    /// The installed apps were read: the list takes their names and icons.
    pub(super) fn name_data_apps(&mut self) {
        self.data_apps.named = true;
        self.restock_data_apps();
    }

    /// Works the list out again: the service's apps, and the installed ones
    /// it has not seen, which used nothing yet.
    fn restock_data_apps(&mut self) {
        let installed = &self.installed.apps;
        let page = &mut self.data_apps;
        let mut known = page.policy.apps.clone();
        let mut add = |id: &str| {
            if !known.iter().any(|app| app.id == id) {
                known.push(App::new(id));
            }
        };
        for app in installed {
            match app.android {
                Some(_) => add(apps::ANDROID),
                None => add(&app.id),
            }
        }
        page.rows = known
            .into_iter()
            .map(|app| {
                let entry = installed.iter().find(|entry| entry.id == app.id);
                let name = match entry {
                    _ if app.id == apps::ANDROID => tr("Android apps").to_owned(),
                    Some(entry) => entry.name.clone(),
                    None => app.id.trim_end_matches(".desktop").to_owned(),
                };
                Row {
                    name: name.into(),
                    icon: entry.and_then(|entry| entry.icon.clone()),
                    app,
                }
            })
            .collect();
        apps::sort(&mut page.rows, |row| &row.app, |row| &row.name);
        let stopped: Vec<&str> = page
            .rows
            .iter()
            .filter(|row| row.app.state == State::Saver)
            .map(|row| row.name.as_ref())
            .collect();
        page.line = apps::saver_line(page.policy.saver, &stopped).into();
    }

    /// The open cycle's first moment and the next one's.
    fn data_cycle(&self) -> (i64, i64) {
        let known = self
            .data_usage
            .usage
            .as_ref()
            .map(|usage| (usage.cycle.start, usage.cycle.end));
        apps::cycle(known, clock::seconds_now())
    }

    /// On Data usage: the Data Saver switch and the way to the apps.
    pub(super) fn data_apps_island(&self, live: bool, cx: &mut Context<Self>) -> Option<Div> {
        self.data_apps.link.as_ref()?;
        let saver = self.saver_row(
            tr("Apps in the background can't use mobile data. Wi-Fi isn't affected.").into(),
            live,
            cx,
        );
        let list = self
            .row(
                PAGE,
                Some(Icon::Apps),
                "Apps and mobile data",
                Some(tr("What each app used, and what it may use").into()),
                (false, true),
            )
            .child(self.chevron());
        let list = self.live(list, live, cx, |this, window, cx| {
            this.open(Screen::DataApps, window, cx)
        });
        Some(
            self.group()
                .child(saver)
                .child(self.separator(self.row_indent()))
                .child(list),
        )
    }

    fn saver_row(&self, line: SharedString, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.data_apps.policy.saver;
        let row = self
            .row(
                "data-saver",
                Some(Icon::DataSaver),
                "Data Saver",
                Some(line),
                (true, false),
            )
            .child(self.toggle(on));
        self.live(row, live, cx, move |this, _, cx| {
            this.data_apps.policy.saver = !on;
            this.policy_call(
                "Could not change Data Saver: {why}",
                cx,
                move |link| async move { link.set_saver(!on).await },
            );
        })
    }

    pub(super) fn data_apps_screen(
        &self,
        layer: Layer,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let page = &self.data_apps;
        if !page.read {
            return Vec::new();
        }
        if !page.runs() {
            return vec![self.missing(
                Icon::Apps,
                "Not available",
                tr("This phone does not count mobile data by app"),
            )];
        }
        let live = layer.live();
        let saver = vec![
            self.group()
                .child(self.saver_row(page.line.clone(), live, cx)),
            self.fine("Data Saver never stops the app on screen."),
        ];
        let mut list = Vec::new();
        if page.named {
            let (start, end) = self.data_cycle();
            let used = page.rows.partition_point(|row| row.app.total() > 0);
            let (used, unused) = page.rows.split_at(used);
            if !used.is_empty() {
                list.push(self.chip_row(fill(
                    "Mobile data since {date}",
                    &[("date", &pace::day(start))],
                )));
                list.push(self.data_app_rows(used.iter(), Some(end), live, cx));
                list.extend(self.uncounted());
            }
            let rest = |stopped: bool| {
                unused
                    .iter()
                    .filter(|row| (row.app.state == State::Saver) == stopped)
                    .collect::<Vec<_>>()
            };
            // Before anything is counted, the stopped apps are the news.
            let parts = if used.is_empty() {
                vec![("Stopped now", rest(true)), ("Other apps", rest(false))]
            } else {
                vec![("No mobile data used", unused.iter().collect())]
            };
            for (title, rows) in parts {
                if !rows.is_empty() {
                    list.push(self.chip_row(title));
                    // Under "Stopped now" the rows need not say it again.
                    let end = (title != "Stopped now").then_some(end);
                    list.push(self.data_app_rows(rows.into_iter(), end, live, cx));
                }
            }
        }
        self.columns(width, saver, list)
    }

    /// What the SIM used that no app stands for.
    fn uncounted(&self) -> Option<Div> {
        let counted = self.data_usage.usage.as_ref()?.cycle.counted;
        let apps: u64 = self.data_apps.rows.iter().map(|row| row.app.total()).sum();
        let left = counted.checked_sub(apps).filter(|left| *left >= pace::MB)?;
        Some(self.fine(fill(
            "Another {amount} went to the system, or was not counted by app.",
            &[("amount", &pace::amount(left))],
        )))
    }

    /// Rows of apps, each with its state under its name when `end`, the
    /// cycle's end, is given.
    fn data_app_rows<'a>(
        &self,
        rows: impl ExactSizeIterator<Item = &'a Row>,
        end: Option<i64>,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let most = self.data_apps.rows.first().map_or(0, |row| row.app.total());
        self.rows_island(
            rows,
            self.row_pad() + APP_ICON + self.row_gap(),
            |row, _| self.data_app_row(row, most, end, live, cx),
        )
    }

    fn data_app_row(
        &self,
        row: &Row,
        most: u64,
        end: Option<i64>,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let space = &self.theme().space;
        let total = row.app.total();
        let top = div()
            .flex()
            .items_baseline()
            .gap(px(self.m(space.gap_control)))
            .child(self.title_text(row.name.clone()).flex_1().min_w_0())
            .when(total > 0, |top| {
                top.child(self.body_text(apps::size(total), self.ink()).flex_none())
            });
        // How much of the most any app used: longer is more.
        let bar = (total > 0).then(|| {
            let height = self.m(space.highlight);
            div()
                .h(px(height))
                .min_w(px(height))
                .w(relative(total as f32 / most.max(1) as f32))
                .rounded_full()
                .bg(self.ink2())
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(self.m(space.highlight)))
            .child(top)
            .children(bar)
            .children(
                end.and_then(|end| row.app.line(self.data_apps.policy.saver, end))
                    .map(|line| self.body_text(line, self.ink3())),
            );
        let id: SharedString = row.app.id.clone().into();
        let element = self
            .frame_lit(id.clone(), false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(self.data_app_icon(row))
            .child(words)
            .child(self.chevron());
        self.live(element, live, cx, move |this, _, cx| {
            this.show_data_app(id.clone(), cx)
        })
    }

    fn data_app_icon(&self, row: &Row) -> Div {
        let picture: AnyElement = match &row.icon {
            Some(path) => img(path.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None if row.app.id == apps::ANDROID => {
                self.tile(Icon::Android, APP_ICON).into_any_element()
            }
            None => self.tile(Icon::Apps, APP_ICON).into_any_element(),
        };
        div().flex_none().size(px(APP_ICON)).child(picture)
    }

    /// One app's sheet, over the page.
    pub(super) fn show_data_app(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.data_apps.held = None;
        self.show(Dialog::DataApp { id }, cx);
    }

    /// What the sheet of the app `id` shows.
    pub(super) fn data_app_sheet(&self, id: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let height = self.window_pixels.1 as f32 / self.scale * SHEET_SHARE;
        let sheet = div()
            .id("data-app")
            .flex()
            .flex_col()
            .max_h(px(height))
            .overflow_y_scroll()
            .py(px(self.row_pad()));
        let Some(row) = self.data_apps.row(id) else {
            return sheet;
        };
        let app = &row.app;
        let (start, end) = self.data_cycle();
        let android = app.id == apps::ANDROID;
        let group = |rows: Vec<AnyElement>| div().flex().flex_col().children(rows);
        sheet
            .child(self.data_app_head(row, start))
            .child(self.data_app_split(app))
            .child(self.mobile_switch(app, cx))
            .child(self.separator(0.0))
            .child(
                group(vec![
                    self.background_switch(app, cx).into_any_element(),
                    self.unrestricted_switch(app, cx).into_any_element(),
                ])
                .when(!app.mobile, |rows| rows.opacity(self.faint())),
            )
            .child(self.separator(0.0))
            .child(self.limit_rows(app, end, cx))
            .when(android, |sheet| {
                sheet
                    .child(self.separator(0.0))
                    .child(self.android_settings_row(cx))
            })
    }

    fn faint(&self) -> f32 {
        self.theme().states.disabled
    }

    /// The app's icon and name, and what it used since the cycle's start.
    fn data_app_head(&self, row: &Row, start: i64) -> Div {
        let used = fill(
            "{used} since {date}",
            &[
                ("used", &apps::size(row.app.total())),
                ("date", &pace::day(start)),
            ],
        );
        let line = if row.app.id == apps::ANDROID {
            let count = self
                .installed
                .apps
                .iter()
                .filter(|app| app.android.is_some())
                .count();
            let together = fill("All {count} together.", &[("count", &count.to_string())]);
            format!("{together} {used}")
        } else {
            used
        };
        div()
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .px(px(self.row_pad()))
            .pb(px(self.row_pad()))
            .child(self.data_app_icon(row))
            .child(self.text_column(row.name.clone(), Some(line.into())))
    }

    /// The app's use as one bar in two parts, each over its size: on screen
    /// and in the background.
    fn data_app_split(&self, app: &App) -> Div {
        let space = &self.theme().space;
        let thick = self.m(space.gap_control);
        let part = |bytes: u64, ink| {
            div()
                .h_full()
                .w(relative(bytes as f32 / app.total().max(1) as f32))
                .rounded_full()
                .bg(ink)
        };
        let bar = div()
            .h(px(thick))
            .rounded_full()
            .when(app.total() == 0, |bar| bar.bg(control_fill(&self.look)))
            .flex()
            .gap(px(self.m(space.gap_line)))
            .children((app.front > 0).then(|| part(app.front, self.ink())))
            .children((app.back > 0).then(|| part(app.back, self.ink3())));
        let side = |bytes: u64, label: &'static str| {
            div()
                .flex()
                .flex_col()
                .child(self.title_text(apps::size(bytes)))
                .child(self.body_text(label, self.ink3()))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(self.m(space.gap_control)))
            .px(px(self.row_pad()))
            .pb(px(self.row_pad()))
            .child(bar)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(side(app.front, "On screen"))
                    .child(side(app.back, "In the background").items_end()),
            )
    }

    /// A switch of the sheet: `change` makes the app's new settings from
    /// those it has when tapped. One that is not `ready` does nothing.
    #[expect(clippy::too_many_arguments)]
    fn app_switch(
        &self,
        app: &App,
        id: &'static str,
        title: &'static str,
        detail: Option<String>,
        on: bool,
        ready: bool,
        cx: &mut Context<Self>,
        change: impl Fn(&mut App) + 'static,
    ) -> Stateful<Div> {
        let row = self
            .row(id, None, title, detail.map(Into::into), (false, false))
            .child(self.toggle(on));
        if !ready {
            return row;
        }
        let app = app.id.clone();
        self.press(self.hovered(row), cx, move |this, _, cx| {
            this.change_data_app(&app, &change, cx)
        })
    }

    fn mobile_switch(&self, app: &App, cx: &mut Context<Self>) -> Stateful<Div> {
        let detail = (!app.mobile).then(|| tr("Wi-Fi only").to_owned());
        self.app_switch(
            app,
            "app-mobile",
            "Mobile data",
            detail,
            app.mobile,
            true,
            cx,
            |app| app.mobile = !app.mobile,
        )
    }

    fn background_switch(&self, app: &App, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = app.background.allowed();
        let detail = if on {
            tr("Also when it isn't on screen")
        } else {
            tr("Only while it's on screen")
        };
        self.app_switch(
            app,
            "app-background",
            "Background data",
            Some(detail.to_owned()),
            on,
            app.mobile,
            cx,
            |app| app.background = Background::of(!app.background.allowed(), false),
        )
    }

    fn unrestricted_switch(&self, app: &App, cx: &mut Context<Self>) -> Stateful<Div> {
        let allowed = app.background.allowed();
        self.app_switch(
            app,
            "app-unrestricted",
            "Unrestricted data",
            Some(tr("Also while Data Saver is on").to_owned()),
            app.background.unrestricted(),
            app.mobile && allowed,
            cx,
            |app| app.background = Background::of(true, !app.background.unrestricted()),
        )
        .when(app.mobile && !allowed, |row| row.opacity(self.faint()))
    }

    /// The app's own limit: its switch, and while it is on a bar to set it.
    fn limit_rows(&self, app: &App, end: i64, cx: &mut Context<Self>) -> Div {
        let lifted = app.lifted();
        let limit = self.data_apps.held.unwrap_or(app.limit);
        let on = app.limit > 0 && !lifted;
        let detail = if lifted {
            fill(
                "None until {date}, then {limit}",
                &[
                    ("date", &pace::day(end)),
                    ("limit", &pace::amount(app.limit)),
                ],
            )
        } else if app.state == State::Limit && self.data_apps.held.is_none() {
            fill(
                "Reached at {limit}. Off until {date}",
                &[
                    ("limit", &pace::amount(app.limit)),
                    ("date", &pace::day(end)),
                ],
            )
        } else if on {
            pace::fill_amount("Mobile data stops at {limit}", limit)
        } else {
            tr("None").to_owned()
        };
        let switch = self.app_switch(
            app,
            "app-limit",
            "Limit",
            Some(detail),
            on,
            app.mobile,
            cx,
            move |app| app.limit = if on { 0 } else { app.first_limit() },
        );
        let bar = on.then(|| {
            let reach = app.limit_reach();
            let id = app.id.clone();
            let slide = Rc::new(
                move |this: &mut Self, level: f32, done: bool, cx: &mut Context<Self>| {
                    let limit = apps::limit_at(level, reach);
                    this.data_apps.held = (!done).then_some(limit);
                    if done {
                        this.change_data_app(&id, &|app| app.limit = limit, cx);
                    }
                    cx.notify();
                },
            );
            let level = (limit as f32 / reach as f32, None);
            div()
                .px(px(self.row_pad()))
                .pb(px(self.row_pad()))
                .child(self.slider("app-limit-bar".into(), level, app.mobile, cx, slide))
        });
        div()
            .flex()
            .flex_col()
            .child(switch)
            .children(bar)
            .when(!app.mobile, |rows| rows.opacity(self.faint()))
    }

    /// Android decides between its own apps, in its own Settings.
    fn android_settings_row(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let row = self
            .row(
                "android-settings",
                None,
                "Choose between Android apps",
                Some(tr("In Android's own settings").into()),
                (true, true),
            )
            .child(self.chevron());
        self.press(self.hovered(row), cx, |this, window, cx| {
            this.dismiss(window, cx);
            let settings = Android {
                package: ANDROID_SETTINGS.to_owned(),
                component: None,
            };
            cx.spawn(async move |this, cx| {
                let opened = cx
                    .background_spawn(async move { droidloom::open(&settings) })
                    .await;
                if let Err(why) = opened {
                    let _ = this.update(cx, |view, cx| {
                        view.note(
                            fill("Could not open Android's settings: {why}", &[("why", &why)]),
                            cx,
                        )
                    });
                }
            })
            .detach();
        })
    }

    /// Changes one app's settings: shown at once, then sent.
    fn change_data_app(&mut self, id: &str, change: &dyn Fn(&mut App), cx: &mut Context<Self>) {
        let Some(mut app) = self.data_apps.row(id).map(|row| row.app.clone()) else {
            return;
        };
        change(&mut app);
        let known = &mut self.data_apps.policy.apps;
        match known.iter_mut().find(|each| each.id == app.id) {
            Some(each) => *each = app.clone(),
            None => known.push(app.clone()),
        }
        self.policy_call(
            "Could not change the app: {why}",
            cx,
            move |link| async move { link.set_app(&app).await },
        );
    }

    /// Sends one change to the service, already shown. A refusal says why on
    /// a chip, and the page goes back to what the service has.
    fn policy_call<F>(
        &mut self,
        failed: &'static str,
        cx: &mut Context<Self>,
        call: impl FnOnce(Link) -> F + 'static,
    ) where
        F: Future<Output = zbus::Result<()>> + 'static,
    {
        self.restock_data_apps();
        cx.notify();
        let Some(link) = self.data_apps.link.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let Err(error) = call(link.clone()).await else {
                return;
            };
            let Refusal(why) = error.into();
            let now = link.read().await;
            let _ = this.update(cx, |view, cx| {
                if let Ok(now) = now {
                    view.data_apps.policy = now;
                    view.restock_data_apps();
                }
                view.note(fill(failed, &[("why", &say(why.as_str()))]), cx)
            });
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "data_apps_tests.rs"]
mod tests;
