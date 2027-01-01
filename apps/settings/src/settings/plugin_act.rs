//! What a press on a plugin's page asks of the plugin, and the sheet an
//! `action` asks on first. A request is named by an id of its own, and
//! asking again after no clear answer sends the same id: the plugin then
//! does it once, however often it is asked.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use denial_look::words::tr;
use gpui::{Context, Div, FontWeight, Hsla, SharedString, Stateful, div, prelude::*, px};
use serde_json::{Value, json};

use super::parts::{Fill, ROW_GAP};
use super::plugin_meters::{Bar, Columns, column};
use super::plugin_options::Kind;
use super::plugin_rows::{BODY_SIZE, Confirm, GAP_CONTROL};
use super::{Dialog, Settings};
use crate::denial::Refusal;

/// What a sheet says after no clear answer: asking again sends the same id.
const UNCLEAR: &str = "No clear answer. Trying again won't use a second refill.";

/// A row, by its page's id and its own.
pub(super) type Place = (String, String);

/// One request: the button `action` of a row, under the id `request`.
#[derive(Clone, Debug, PartialEq)]
struct Ask {
    page: String,
    row: String,
    action: String,
    request: String,
}

impl Ask {
    fn new(page: &str, row: &str, action: &str) -> std::io::Result<Self> {
        Ok(Self {
            page: page.to_owned(),
            row: row.to_owned(),
            action: action.to_owned(),
            request: request_id()?,
        })
    }

    fn place(&self) -> Place {
        (self.page.clone(), self.row.clone())
    }

    fn params(&self) -> Value {
        json!({
            "page": self.page,
            "row": self.row,
            "action": self.action,
            "requestId": self.request,
        })
    }
}

/// A new id for a request: a lowercase UUID v4, as the kernel makes them.
fn request_id() -> std::io::Result<String> {
    let id = std::fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    Ok(id.trim().to_owned())
}

/// How a request ended, and what the plugin said about it.
#[derive(Clone, Debug, PartialEq)]
enum Outcome {
    Done(String),
    Refused(String),
    /// It may have run, or not.
    Uncertain(String),
}

impl Outcome {
    /// Only an answer that says so means it did not run: anything unclear,
    /// a timeout and a closed connection among them, is uncertain. `unclear`
    /// when an earlier try of the same request was: that a later one never
    /// reached the plugin then settles nothing, and a new request could do
    /// it twice.
    fn of(answer: Result<Value, Refusal>, unclear: bool) -> Self {
        match answer {
            Ok(answer) => {
                let said = answer["message"].as_str().unwrap_or_default().to_owned();
                match answer["result"].as_str() {
                    Some("done") => Outcome::Done(said),
                    Some("refused") => Outcome::Refused(said),
                    _ => Outcome::Uncertain(said),
                }
            }
            Err(Refusal(code)) => match undelivered(&code) {
                Some(why) if !unclear => Outcome::Refused(tr(why).to_owned()),
                _ => Outcome::Uncertain(String::new()),
            },
        }
    }
}

/// Why Denial never gave a press to the plugin; None when it may have.
fn undelivered(code: &str) -> Option<&'static str> {
    Some(match code {
        "locked" => "Unlock the screen first.",
        "not_found" => "This plugin is not running.",
        "busy" => "Denial is busy. Try again later.",
        "failed" => "The plugin didn't get it.",
        "unknown_method"
        | "unsupported_version"
        | "invalid_request"
        | "invalid_params"
        | "unsupported" => "Denial can't do this yet.",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Asking,
    Sending,
    Done,
    Refused(String),
    Uncertain(String),
}

/// What an `action` asks on: its question as the plugin last put it, and
/// how far its request is.
#[derive(Clone, Debug)]
struct Sheet {
    ask: Ask,
    confirm: Confirm,
    /// The plugin still offers the action.
    offered: bool,
    /// One try of the request had no clear answer: it may have run.
    unclear: bool,
    step: Step,
}

impl Sheet {
    /// Whether its button sends the request now.
    fn ready(&self) -> bool {
        match self.step {
            Step::Asking => self.offered && self.confirm.held.is_none(),
            Step::Uncertain(_) => true,
            Step::Sending | Step::Done | Step::Refused(_) => false,
        }
    }

    /// What it says under its bars, and whether that takes the line's place.
    fn said(&self) -> (SharedString, bool) {
        let or = |said: &str, plain: &'static str| -> SharedString {
            if said.is_empty() {
                tr(plain).into()
            } else {
                said.to_owned().into()
            }
        };
        match (&self.step, &self.confirm.held) {
            (Step::Sending, _) => (tr("Waiting for an answer").into(), false),
            (Step::Refused(said), _) => (or(said, "It was refused."), true),
            (Step::Uncertain(said), _) => (or(said, UNCLEAR), true),
            (Step::Asking, Some(held)) => (held.clone().into(), true),
            _ => (self.confirm.line.clone().into(), false),
        }
    }
}

/// The requests on their way, and the sheets asked on. A sheet whose
/// request has no clear answer is kept when it closes: opened again, it
/// goes on with that request instead of making a second one.
#[derive(Default)]
pub(super) struct PluginActs {
    sheets: HashMap<Place, Sheet>,
    sending: HashSet<Place>,
}

impl Settings {
    /// Whether a request of this row is on its way.
    pub(super) fn plugin_acts(&self, page: &str, row: &str) -> bool {
        let place = (page.to_owned(), row.to_owned());
        // A sheet's row stays open to its sheet.
        self.plugin_options.acts.sending.contains(&place)
            && !self.plugin_options.acts.sheets.contains_key(&place)
    }

    /// A press on one of an `actions` row's buttons.
    pub(super) fn press_plugin_button(
        &mut self,
        page: &str,
        row: &str,
        button: &str,
        cx: &mut Context<Self>,
    ) {
        match Ask::new(page, row, button) {
            Ok(ask) => self.send_plugin_ask(ask, cx),
            Err(_) => self.note("Could not make the request", cx),
        }
    }

    /// A press on an `action` row: asks on its sheet first when the plugin
    /// has something to ask.
    pub(super) fn start_plugin_action(&mut self, page: &str, row: &str, cx: &mut Context<Self>) {
        if self.pick_plugin_choice(page, row, cx) {
            return;
        }
        let Some((button, confirm)) = self.plugin_action(page, row) else {
            return;
        };
        let Some(confirm) = confirm else {
            return self.press_plugin_button(page, row, &button, cx);
        };
        let place = (page.to_owned(), row.to_owned());
        let open = self
            .plugin_options
            .acts
            .sheets
            .get(&place)
            .is_some_and(|sheet| matches!(sheet.step, Step::Sending | Step::Uncertain(_)));
        if !open {
            let Ok(ask) = Ask::new(page, row, &button) else {
                return self.note("Could not make the request", cx);
            };
            let sheet = Sheet {
                ask,
                confirm,
                offered: true,
                unclear: false,
                step: Step::Asking,
            };
            self.plugin_options.acts.sheets.insert(place.clone(), sheet);
        }
        self.show(Dialog::PluginAct { place }, cx);
    }

    /// Shows the choices of an `action` row that has some: the picked one's
    /// value is the button that is pressed. False for any other row.
    fn pick_plugin_choice(&mut self, page: &str, row: &str, cx: &mut Context<Self>) -> bool {
        let found = self
            .plugin_page(page)
            .and_then(|page| page.rows.iter().find(|other| other.id == row));
        let Some(Kind::Action {
            button,
            choices,
            picked,
            ..
        }) = found.map(|row| &row.kind)
        else {
            return false;
        };
        if choices.is_empty() {
            return false;
        }
        if !button.enabled {
            return true;
        }
        let picked = choices.iter().position(|choice| choice.value == *picked);
        let title = found.map(|row| row.label.clone()).unwrap_or_default();
        let options = choices
            .iter()
            .map(|choice| choice.label.clone().into())
            .collect();
        let values: Vec<_> = choices.iter().map(|choice| choice.value.clone()).collect();
        let (page, row) = (page.to_owned(), row.to_owned());
        self.show(
            Dialog::Pick {
                title: title.into(),
                options,
                picked: picked.unwrap_or(usize::MAX),
                pick: Rc::new(move |this, ix, _, cx| {
                    if picked != Some(ix) {
                        this.press_plugin_button(&page, &row, &values[ix], cx)
                    }
                }),
            },
            cx,
        );
        true
    }

    /// The button of an `action` row that can be pressed now, and what it
    /// asks first.
    fn plugin_action(&self, page: &str, row: &str) -> Option<(String, Option<Confirm>)> {
        let row = self
            .plugin_page(page)?
            .rows
            .iter()
            .find(|other| other.id == row)?;
        match &row.kind {
            Kind::Action {
                button, confirm, ..
            } if button.enabled => Some((button.id.clone(), confirm.clone())),
            _ => None,
        }
    }

    /// Takes over what the plugin's pages say now into the sheets that
    /// still ask.
    pub(super) fn follow_plugin_sheets(&mut self) {
        let asking: Vec<Place> = self
            .plugin_options
            .acts
            .sheets
            .iter()
            .filter(|(_, sheet)| sheet.step == Step::Asking)
            .map(|(place, _)| place.clone())
            .collect();
        for place in asking {
            let now = self
                .plugin_action(&place.0, &place.1)
                .and_then(|(_, confirm)| confirm);
            if let Some(sheet) = self.plugin_options.acts.sheets.get_mut(&place) {
                sheet.offered = now.is_some();
                if let Some(confirm) = now {
                    sheet.confirm = confirm;
                }
            }
        }
    }

    /// Sends the request of the sheet of `place`: its first time, or again
    /// after no clear answer.
    pub(super) fn send_plugin_sheet(&mut self, place: &Place, cx: &mut Context<Self>) {
        let Some(sheet) = self.plugin_options.acts.sheets.get_mut(place) else {
            return;
        };
        if !sheet.ready() {
            return;
        }
        sheet.step = Step::Sending;
        let ask = sheet.ask.clone();
        self.send_plugin_ask(ask, cx);
    }

    fn send_plugin_ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if !self.plugin_options.acts.sending.insert(ask.place()) {
            return;
        }
        let sheet = self.plugin_options.acts.sheets.get(&ask.place());
        let unclear = sheet.is_some_and(|sheet| sheet.unclear);
        let link = self.denial.link.clone();
        cx.spawn(async move |this, cx| {
            let outcome = Outcome::of(link.act_on_plugin(ask.params()).await, unclear);
            let _ = this.update(cx, |view, cx| {
                view.plugin_answered(&ask.place(), outcome, cx)
            });
        })
        .detach();
        cx.notify();
    }

    fn plugin_answered(&mut self, place: &Place, outcome: Outcome, cx: &mut Context<Self>) {
        self.plugin_options.acts.sending.remove(place);
        let shown =
            matches!(self.dialog.active(), Some(Dialog::PluginAct { place: up }) if up == place);
        let sheet = self
            .plugin_options
            .acts
            .sheets
            .get_mut(place)
            .filter(|sheet| sheet.step == Step::Sending);
        let asked = sheet.is_some();
        if let Some(sheet) = sheet {
            sheet.unclear |= matches!(outcome, Outcome::Uncertain(_));
            sheet.step = match &outcome {
                Outcome::Done(_) => Step::Done,
                Outcome::Refused(said) => Step::Refused(said.clone()),
                Outcome::Uncertain(said) => Step::Uncertain(said.clone()),
            };
        }
        // An open sheet says itself what went wrong; anything else goes on a
        // chip.
        let said = match outcome {
            Outcome::Done(said) => {
                if shown {
                    self.close_dialog();
                }
                Some(said)
            }
            Outcome::Refused(_) | Outcome::Uncertain(_) if shown => None,
            Outcome::Refused(said) if said.is_empty() => Some(tr("It was refused.").to_owned()),
            Outcome::Uncertain(_) if asked => Some(tr(UNCLEAR).to_owned()),
            // A button without a sheet, as a pin: its next press is a new request.
            Outcome::Uncertain(said) if said.is_empty() => {
                Some(tr("No clear answer. This page will show what happened.").to_owned())
            }
            Outcome::Refused(said) | Outcome::Uncertain(said) => Some(said),
        };
        if let Some(said) = said.filter(|said| !said.is_empty()) {
            self.note(said, cx);
        }
        self.read_plugin_pages_now(cx);
        cx.notify();
    }

    /// The sheet of `place`: what is left now and after, one line, and the
    /// answers.
    pub(super) fn plugin_sheet(
        &self,
        place: &Place,
        island: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(sheet) = self.plugin_options.acts.sheets.get(place) else {
            return island;
        };
        let confirm = &sheet.confirm;
        let columns = Columns::of(confirm.before.iter().chain(&confirm.after));
        let words = [tr("Now"), tr("After")];
        let widest = words.iter().map(|word| word.chars().count()).max();
        let side = column(widest.unwrap_or(0), BODY_SIZE);
        let gap = px(ROW_GAP);
        let bars = |word: &'static str, bars: &[Bar]| {
            (!bars.is_empty()).then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP_CONTROL))
                    .child(
                        self.plugin_body_text(word, self.plugin_ink())
                            .font_weight(FontWeight::MEDIUM)
                            .flex_none()
                            .w(side),
                    )
                    .child(
                        self.meters(bars, columns, BODY_SIZE * 0.75)
                            .flex_1()
                            .min_w_0(),
                    )
            })
        };
        let (said, instead) = sheet.said();
        let sending = sheet.step == Step::Sending;
        // The request goes on when the sheet closes, so nothing is cancelled.
        let away = if sending { "Close" } else { "Cancel" };
        let go: SharedString = match sheet.step {
            Step::Uncertain(_) => tr("Try again").into(),
            _ => confirm.confirm_label.clone().into(),
        };
        self.form(island)
            .child(self.dialog_title(confirm.title.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .py(gap)
                    .children(bars(words[0], &confirm.before))
                    .children(bars(words[1], &confirm.after)),
            )
            .child(self.plugin_said(
                said,
                if instead {
                    self.plugin_ink()
                } else {
                    self.plugin_ink2()
                },
            ))
            .child(
                self.buttons([
                    self.button(
                        "cancel",
                        away,
                        Fill::Control,
                        true,
                        cx,
                        |this, window, cx| this.dismiss(window, cx),
                    ),
                    self.button(
                        "answer",
                        go,
                        Fill::Control,
                        sheet.ready(),
                        cx,
                        |this, window, cx| this.submit_dialog(window, cx),
                    ),
                ])
                .pt(gap),
            )
    }

    /// What the sheet says; the lines after its first are quieter.
    fn plugin_said(&self, said: SharedString, ink: Hsla) -> Div {
        div()
            .flex()
            .flex_col()
            .children(said.lines().enumerate().map(|(ix, line)| {
                self.plugin_body_text(line.to_owned(), if ix == 0 { ink } else { self.plugin_ink2() })
            }))
    }
}

#[cfg(test)]
#[path = "plugin_act_tests.rs"]
mod tests;
