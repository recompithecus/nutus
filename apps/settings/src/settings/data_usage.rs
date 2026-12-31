//! Mobile network › Data usage (`settings data-usage`): the cycle's pace in
//! one sentence over its chart, the limits, and the earlier cycles, for the
//! SIM in use; with two SIMs known, the other one's cycles to read. What
//! the user sets goes to divergence through `usage::Link`; what changes
//! comes back as a fresh `usage::Usage` (`follow_usage`).
//!
//! The lead after a cut-off offers the notification's two actions, Add 1 GB
//! and Turn on anyway; with the limit reached and data still on, Turn off.
//! Tapping Mobile data on the shade after a cut-off still turns data on
//! with no question, as before (an open decision).

use std::future::Future;
use std::rc::Rc;

use denial_look::words::{fill, tr};
use denial_look_gpui::{Icon, control_fill, icon, say};
use gpui::{
    AnyElement, AsyncApp, Context, Div, Focusable, SharedString, Stateful, Transformation,
    WeakEntity, Window, div, prelude::*, px, radians, relative,
};
use serde_json::{Value, json};

use super::{Dialog, Layer, Screen, Settings};
use crate::usage::day;
use crate::usage::pace::{self, Act, GB};
use crate::usage::sims::Sims;
use crate::usage::{self, Link, Past, Refusal, Usage};
use crate::{clock, denial};

/// The page lays the pace and the limits side by side from this wide.
const TWO_COLUMNS: f32 = 760.0;

/// Denial's setting for what the shade's Mobile data tile shows, and its
/// two values, the first where it is not set.
const TILE_SHOWS: &str = "mobileData.tileShows";
const TILE_WORDS: [&str; 2] = ["cycle", "today"];

/// Data usage as Settings knows it.
#[derive(Default)]
pub(super) struct DataUsage {
    /// None while divergence does not run.
    pub(super) link: Option<Link>,
    pub(super) usage: Option<Usage>,
    /// Heard from divergence once at least.
    pub(super) read: bool,
    sims: Option<Sims>,
    /// The other SIM's slot and cycles, while the page shows it.
    other: Option<(u8, Vec<Past>)>,
}

impl Settings {
    /// Follows divergence for as long as the window lives.
    pub(super) async fn follow_usage(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(usage::follow(updates));
        while let Ok(update) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                let (link, usage) = update.unzip();
                let page = &mut view.data_usage;
                let changed = page.usage != usage || page.link.is_some() != link.is_some();
                page.link = link;
                page.usage = usage;
                page.read = true;
                view.note_sim();
                if changed {
                    cx.notify();
                }
            });
            if taken.is_err() {
                return;
            }
        }
    }

    /// Keeps which SIM is in which slot, for the SIM picker.
    fn note_sim(&mut self) {
        let Some(usage) = &self.data_usage.usage else {
            return;
        };
        let state = &self.mobile.state;
        let sims = self.data_usage.sims.get_or_insert_with(Sims::load);
        if sims.note(state.sim_slot, &usage.sim, &state.operator) {
            sims.save();
        }
    }

    /// The line under Data usage on Mobile network.
    pub(super) fn usage_summary(&self) -> Option<SharedString> {
        let c = &self.data_usage.usage.as_ref()?.cycle;
        let used = if c.limit > 0 {
            fill("{amount} used", &[("amount", &pace::of(c.total, c.limit))])
        } else {
            fill("{used} used", &[("used", &pace::amount(c.total))])
        };
        Some(used.into())
    }

    /// The Data usage row on Mobile network, while divergence runs.
    pub(super) fn usage_row(&self, live: bool, cx: &mut Context<Self>) -> Option<Div> {
        self.data_usage.link.as_ref()?;
        let row = self
            .row(
                "data-usage",
                Some(Icon::Graph),
                "Data usage",
                self.usage_summary(),
                (true, true),
            )
            .child(self.chevron());
        Some(
            self.group()
                .child(self.live(row, live, cx, |this, window, cx| {
                    this.leave_data_usage();
                    this.open(Screen::DataUsage, window, cx)
                })),
        )
    }

    pub(super) fn data_usage_screen(
        &self,
        layer: Layer,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let page = &self.data_usage;
        if !page.read {
            return Vec::new();
        }
        let Some(usage) = page.usage.as_ref().filter(|_| page.link.is_some()) else {
            return vec![self.missing(
                Icon::Graph,
                "Data usage is not available",
                "divergence, the data counter, does not run on this phone",
            )];
        };
        let live = layer.live();
        let now = clock::seconds_now();
        let mut pace_side: Vec<Div> = self.data_apps_island(live, cx).into_iter().collect();
        let mut limits_side = Vec::new();
        match &page.other {
            Some((slot, cycles)) => {
                pace_side.push(self.other_lead(*slot, cycles));
                limits_side.extend(self.earlier(cycles.iter().skip(1)));
            }
            None => {
                pace_side.push(self.lead_island(usage, now, live, cx));
                if usage.cycle.limit > 0 {
                    pace_side.push(self.group().child(self.tile_row(live, cx)));
                }
                limits_side.push(self.chip_row("Limits"));
                limits_side.push(self.limits_island(usage, live, cx));
                limits_side
                    .push(self.fine("Counted by this phone. Your carrier's count may differ."));
                limits_side.extend(self.earlier(usage.earlier.iter()));
            }
        }
        self.columns(width, pace_side, limits_side)
    }

    /// `left` and `right` side by side on a page wide enough, else `right`
    /// under `left`.
    pub(super) fn columns(&self, width: f32, mut left: Vec<Div>, right: Vec<Div>) -> Vec<Div> {
        if width < TWO_COLUMNS {
            left.extend(right);
            return left;
        }
        let column = |parts: Vec<Div>| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(self.gap()))
                .children(parts)
        };
        vec![
            div()
                .flex()
                .items_start()
                .gap(px(self.gap()))
                .child(column(left))
                .child(column(right)),
        ]
    }

    /// The pace sentence, the line under it, the chart, and the actions
    /// past the limit.
    fn lead_island(&self, usage: &Usage, now: i64, live: bool, cx: &mut Context<Self>) -> Div {
        let c = &usage.cycle;
        let lead = pace::lead(c, now);
        let acts = (!lead.acts.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(self.m(self.theme().space.gap_control)))
                .children(lead.acts.iter().map(|&act| {
                    self.word_button(act.label(), live, cx, move |this, _, cx| {
                        this.usage_act(act, cx)
                    })
                }))
        });
        self.group()
            .p(px(self.row_pad()))
            .flex()
            .flex_col()
            .gap(px(self.row_pad()))
            .child(self.lead_words(lead.title, lead.line))
            .child(self.usage_chart(c, now))
            .children(day::today(usage.day, c, now).map(|today| self.today_block(today)))
            .children(acts)
    }

    /// What the shade's Mobile data tile shows: the cycle, or today. Only
    /// with a limit, since without one a day has no amount.
    fn tile_row(&self, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let today = self.kept(TILE_SHOWS).and_then(Value::as_str) == Some(TILE_WORDS[1]);
        self.options_row(
            TILE_SHOWS,
            "Mobile data tile shows",
            None,
            &["This cycle", "Today"],
            usize::from(today),
            live,
            (true, true),
            cx,
            Rc::new(|this, option, _, cx| {
                let word = TILE_WORDS[option];
                this.change(
                    "Mobile data tile shows",
                    move |document| denial::put(document, TILE_SHOWS, json!(word)),
                    cx,
                )
            }),
        )
    }

    /// Today under the chart: what is left of the day's safe amount, a bar
    /// of what is used of it, and what the next days get.
    fn today_block(&self, today: day::Today) -> Div {
        let space = &self.theme().space;
        let thick = self.m(space.highlight);
        let bar = div()
            .h(px(thick))
            .rounded_full()
            .overflow_hidden()
            .bg(control_fill(&self.look))
            .child(
                div()
                    .h_full()
                    .w(relative(today.used))
                    .rounded_full()
                    .bg(self.ink()),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(self.m(space.gap_control)))
            .child(self.separator(0.0))
            .child(
                div()
                    .pt(px(self.m(space.gap_control)))
                    .flex()
                    .items_baseline()
                    .gap(px(self.m(space.gap_control)))
                    .child(self.title_text(today.title).flex_1().min_w_0())
                    .child(self.body_text(today.whole, self.ink3()).flex_none()),
            )
            .child(bar)
            .child(self.body_text(today.line, self.ink3()))
    }

    /// The other SIM's lead: its open cycle, and that its limits are set
    /// while it is the SIM in use.
    fn other_lead(&self, slot: u8, cycles: &[Past]) -> Div {
        let (title, line) = match cycles.first() {
            Some(open) => (
                fill(
                    "{used} used since {date}",
                    &[
                        ("used", &pace::amount(open.total)),
                        ("date", &pace::day(open.start)),
                    ],
                ),
                fill(
                    "Its limits are set while it is the SIM used. SIM {slot} is not in use.",
                    &[("slot", &slot.to_string())],
                ),
            ),
            None => (
                tr("Nothing counted yet").to_owned(),
                tr("This phone counts a SIM while it is the SIM used.").to_owned(),
            ),
        };
        self.group()
            .p(px(self.row_pad()))
            .child(self.lead_words(title, line))
    }

    fn lead_words(&self, title: String, line: String) -> Div {
        let heading = self.m(self.theme().type_scale.heading);
        div()
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_line)))
            .child(
                div()
                    .text_size(px(heading))
                    .line_height(px(heading * 1.2))
                    .font_weight(self.medium())
                    .text_color(self.ink())
                    .child(say(title)),
            )
            .child(self.body_text(line, self.ink2()))
    }

    /// Words that act, in the ink at medium weight, with no fill: as a
    /// notification's actions.
    fn word_button(
        &self,
        label: &'static str,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let target = self.m(self.theme().sizes.target);
        let button = div()
            .id(label)
            .debug_selector(move || format!("button-{label}"))
            .h(px(target))
            .flex()
            .items_center()
            .text_size(px(self.title_size()))
            .font_weight(self.medium())
            .text_color(self.ink())
            .child(say(label));
        if live {
            self.tappable(button, cx, action)
        } else {
            button
        }
    }

    fn limits_island(&self, usage: &Usage, live: bool, cx: &mut Context<Self>) -> Div {
        let c = &usage.cycle;
        let day = usage.cycle_day;
        let cycle = self
            .row("cycle-day", None, "Cycle starts on", None, (true, false))
            .child(self.value(fill("Day {day}", &[("day", &day.to_string())])))
            .child(self.chevron());
        let cycle = self.live(cycle, live, cx, move |this, _, cx| {
            this.ask_cycle_day(day, cx)
        });
        let warn = self.amount_row(
            "warn",
            "Warn me",
            (c.warning > 0).then(|| pace::fill_amount("At {limit}", c.warning)),
            c.warning,
            Amount::Warning,
            live,
            cx,
        );
        let off_detail = match c.phase {
            pace::Phase::Overridden => {
                Some(fill("Paused until {date}", &[("date", &pace::day(c.end))]))
            }
            _ => (c.limit > 0).then(|| pace::fill_amount("At {limit}", c.limit)),
        };
        let off = self.amount_row(
            "limit",
            "Turn mobile data off",
            off_detail,
            c.limit,
            Amount::Limit,
            live,
            cx,
        );
        let correct = self
            .row(
                "correct",
                None,
                "Correct usage",
                Some(tr("Set this cycle to your carrier's figure").into()),
                (false, true),
            )
            .child(self.chevron());
        let total = c.total;
        let correct = self.live(correct, live, cx, move |this, window, cx| {
            this.ask_amount(Amount::Correct, total, window, cx)
        });
        let indent = 0.0;
        self.group()
            .child(cycle)
            .child(self.separator(indent))
            .child(warn)
            .child(self.separator(indent))
            .child(off)
            .child(self.separator(indent))
            .child(correct)
    }

    /// A threshold's row: its switch turns it off, or on by asking for it;
    /// the rest of the row asks for a new value.
    #[expect(clippy::too_many_arguments)]
    fn amount_row(
        &self,
        id: &'static str,
        title: &'static str,
        detail: Option<String>,
        bytes: u64,
        limit: Amount,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = bytes > 0;
        let switch = div()
            .id(SharedString::from(format!("{id}-switch")))
            .child(self.toggle(on));
        let switch = if live {
            self.tappable(switch, cx, move |this, window, cx| {
                if on {
                    this.set_amount(limit, 0, cx);
                } else {
                    this.ask_amount(limit, 0, window, cx);
                }
            })
            .into_any_element()
        } else {
            switch.into_any_element()
        };
        let row = self
            .row(id, None, title, detail.map(Into::into), (false, false))
            .child(switch);
        self.live(row, live, cx, move |this, window, cx| {
            this.ask_amount(limit, bytes, window, cx)
        })
    }

    /// A quiet line under an island.
    pub(super) fn fine(&self, text: impl Into<SharedString>) -> Div {
        self.body_text(text, self.ink3()).px(px(self.row_pad()))
    }

    /// Earlier cycles, newest first, by the month each mostly falls in.
    fn earlier<'a>(&self, cycles: impl Iterator<Item = &'a Past>) -> Vec<Div> {
        let cycles: Vec<&Past> = cycles.take(usage::EARLIER).collect();
        if cycles.is_empty() {
            return Vec::new();
        }
        vec![
            self.chip_row("Earlier cycles"),
            self.rows_island(cycles.into_iter(), 0.0, |past, ends| {
                self.row(
                    SharedString::from(format!("cycle-{}", past.start)),
                    None,
                    pace::month(past.start, past.end),
                    None,
                    ends,
                )
                .child(self.value(pace::amount(past.total)))
            }),
        ]
    }

    /// The SIM pill in the bar: the slot and its network; with two SIMs
    /// known, a tap picks which one the page shows.
    pub(super) fn usage_top_action(
        &self,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = &self.data_usage;
        page.usage.as_ref()?;
        let sims = page.sims.as_ref()?;
        let in_use = self.mobile.state.sim_slot.clamp(1, 2);
        let shown = page.other.as_ref().map_or(in_use, |(slot, _)| *slot);
        let name = |slot: u8| -> String {
            let operator = sims.get(slot).map(|s| s.operator.as_str()).unwrap_or("");
            match operator {
                "" => fill("SIM {slot}", &[("slot", &slot.to_string())]),
                operator => fill(
                    "SIM {slot}, {operator}",
                    &[("slot", &slot.to_string()), ("operator", operator)],
                ),
            }
        };
        let two = sims.two();
        let target = self.m(self.theme().sizes.target);
        let chevron = icon(
            Icon::Chevron,
            px(self.m(self.theme().sizes.chevron)),
            denial_look_gpui::control(&self.look).secondary(),
        )
        .with_transformation(Transformation::rotate(radians(std::f32::consts::FRAC_PI_2)));
        let pill = div()
            .id("sim-pill")
            .flex_none()
            .h(px(target))
            .px(px(self.row_pad()))
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_line)))
            .rounded(px(target / 2.0))
            .bg(denial_look_gpui::control(&self.look).bare())
            .text_size(px(self.body_size()))
            .text_color(denial_look_gpui::control(&self.look).ink())
            .whitespace_nowrap()
            .child(say(name(shown)))
            .when(two, |pill| pill.child(chevron));
        if !two || !layer.live() {
            return Some(pill.into_any_element());
        }
        let options: Vec<SharedString> = [1, 2].map(|slot| name(slot).into()).into();
        Some(
            self.tappable_control(pill, cx, move |this, _, cx| {
                this.show(
                    Dialog::Pick {
                        title: "Show data usage of".into(),
                        options: options.clone(),
                        picked: usize::from(shown - 1),
                        pick: Rc::new(move |this, option, _, cx| {
                            this.show_sim(option as u8 + 1, in_use, cx)
                        }),
                    },
                    cx,
                )
            })
            .into_any_element(),
        )
    }

    /// Shows the SIM in `slot`: the one in use, or the other one's cycles.
    fn show_sim(&mut self, slot: u8, in_use: u8, cx: &mut Context<Self>) {
        if slot == in_use {
            self.data_usage.other = None;
            return cx.notify();
        }
        let sim = self
            .data_usage
            .sims
            .as_ref()
            .and_then(|sims| sims.get(slot))
            .map(|seen| seen.sim.clone());
        let (Some(link), Some(sim)) = (self.data_usage.link.clone(), sim) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let cycles = link.cycles(&sim).await.unwrap_or_default();
            let _ = this.update(cx, |view, cx| {
                view.data_usage.other = Some((slot, cycles));
                cx.notify();
            });
        })
        .detach();
    }

    /// The other SIM gives way when the page closes.
    pub(super) fn leave_data_usage(&mut self) {
        self.data_usage.other = None;
    }

    fn usage_act(&mut self, act: Act, cx: &mut Context<Self>) {
        match act {
            Act::AddGb => self.usage_call("Could not add 1 GB: {why}", cx, |link| async move {
                link.add_to_limit(GB).await
            }),
            Act::Anyway => self.usage_call(
                "Could not turn mobile data on: {why}",
                cx,
                |link| async move { link.override_cycle().await },
            ),
            Act::TurnOff => self.set_mobile_data(false, cx),
        }
    }

    fn ask_cycle_day(&mut self, day: u8, cx: &mut Context<Self>) {
        self.show(
            Dialog::Pick {
                title: "Cycle starts on".into(),
                options: (1..=31u8)
                    .map(|d| fill("Day {day}", &[("day", &d.to_string())]).into())
                    .collect(),
                picked: usize::from(day.clamp(1, 31) - 1),
                pick: Rc::new(|this, option, _, cx| {
                    let day = option as u8 + 1;
                    this.usage_call(
                        "Could not change the cycle: {why}",
                        cx,
                        move |link| async move { link.set_cycle_day(day).await },
                    )
                }),
            },
            cx,
        );
    }

    /// Asks for a size, `bytes` filled in when there is one.
    fn ask_amount(
        &mut self,
        limit: Amount,
        bytes: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = if bytes > 0 {
            pace::amount(bytes)
        } else {
            String::new()
        };
        self.output_field
            .update(cx, |field, cx| field.set_text(initial, cx));
        let (title, detail) = match limit {
            Amount::Warning => (
                "Warn me at",
                "A size in GB, such as 8, or in MB, such as 500 MB.",
            ),
            Amount::Limit => (
                "Turn mobile data off at",
                "A size in GB, such as 10, or in MB. Wi-Fi and texts still work after.",
            ),
            Amount::Correct => (
                "Correct usage",
                "This cycle's use as your carrier counts it, in GB or MB.",
            ),
        };
        self.show(
            Dialog::TextEdit {
                title: title.into(),
                detail,
                valid: Rc::new(|text| pace::parse_amount(text).is_some()),
                save: Rc::new(move |this, text, cx| {
                    if let Some(bytes) = pace::parse_amount(&text) {
                        this.set_amount(limit, bytes, cx);
                    }
                }),
            },
            cx,
        );
        window.focus(&self.output_field.focus_handle(cx), cx);
    }

    fn set_amount(&mut self, limit: Amount, bytes: u64, cx: &mut Context<Self>) {
        match limit {
            Amount::Warning => self.usage_call(
                "Could not set the warning: {why}",
                cx,
                move |l| async move { l.set_warning(bytes).await },
            ),
            Amount::Limit => {
                self.usage_call("Could not set the limit: {why}", cx, move |l| async move {
                    l.set_limit(bytes).await
                })
            }
            Amount::Correct => self.usage_call(
                "Could not correct the usage: {why}",
                cx,
                move |l| async move { l.correct(bytes).await },
            ),
        }
    }

    /// Sends one change to divergence; a refusal says why on a chip. What
    /// changed comes back through `follow_usage`.
    fn usage_call<F>(
        &mut self,
        failed: &'static str,
        cx: &mut Context<Self>,
        call: impl FnOnce(Link) -> F + 'static,
    ) where
        F: Future<Output = Result<(), Refusal>> + 'static,
    {
        let Some(link) = self.data_usage.link.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            if let Err(Refusal(why)) = call(link).await {
                let _ = this.update(cx, |view, cx| {
                    view.note(fill(failed, &[("why", &say(why.as_str()))]), cx)
                });
            }
        })
        .detach();
    }
}

/// What a size the user types sets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Amount {
    Warning,
    Limit,
    Correct,
}
