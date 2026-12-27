//! Speech models and one model's screen (settings/dictation.rs reads
//! them): the models on this phone, the one tried first, downloads with
//! their progress, Try this one first, and Remove.

use denial_look_gpui::{Icon, control_fill};
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px, relative};

use super::dictation::words;
use super::page::FAINT;
use super::parts::Fill;
use super::{Dialog, Layer, Screen, Settings};
use crate::language;
use crate::speech::{self, Model};

impl Settings {
    /// A model's words: its name, its line, and a third line in the
    /// secondary ink when it has something about now.
    fn model_lines(&self, m: &Model, now: Option<SharedString>) -> Div {
        let (name, line) = words(m);
        self.text_column(name, Some(line.into()))
            .children(now.map(|now| self.body_text(now, self.ink2())))
    }

    /// A download's progress: the control tier's rail and a fill in the
    /// secondary ink, never the accent, and the number beside it.
    fn model_meter(&self, progress: f64) -> Div {
        let sizes = &self.theme().sizes;
        let rail = self.m(sizes.rail);
        let share = progress.clamp(0.0, 1.0) as f32;
        div()
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_control)))
            .pt(px(self.m(self.theme().space.gap_control)))
            .child(
                div()
                    .flex_1()
                    .h(px(rail))
                    .rounded(px(rail / 2.0))
                    .bg(control_fill(&self.look))
                    .child(
                        div()
                            .h_full()
                            .w(relative(share))
                            .rounded(px(rail / 2.0))
                            .bg(self.ink2()),
                    ),
            )
            .child(self.value(format!("{} %", (share * 100.0).round() as u32)))
    }

    pub(super) fn speech_models_screen(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        self.dictation_read(false, cx);
        let Some(offer) = self.dictation_offer().cloned() else {
            return vec![self.notice_row("Reading…")];
        };
        let first = offer.first().map(|m| m.id.clone());
        let mut parts = vec![self.notice_row(
            "Dictation starts with the model tried first, then tries the others that speak the dictation language.",
        )];
        let ready: Vec<Model> = offer.models.iter().filter(|m| m.ready()).cloned().collect();
        if ready.is_empty() {
            parts.push(
                self.named(
                    Some("On this phone".into()),
                    false,
                    self.group().child(
                        self.notice_row("None yet. Download one below.")
                            .pb(px(self.row_pad())),
                    ),
                ),
            );
        } else {
            let rows = self.rows_island(ready.into_iter(), self.row_pad(), |m, _| {
                let now = (Some(&m.id) == first.as_ref()).then(|| "Tried first".into());
                let id = m.id.clone();
                let row = self
                    .frame_lit(SharedString::from(format!("speech-{}", m.id)), false)
                    .flex()
                    .items_center()
                    .gap(px(self.row_gap()))
                    .child(self.model_lines(&m, now))
                    .child(self.chevron());
                self.live(row, layer.live(), cx, move |this, window, cx| {
                    this.open(
                        Screen::SpeechModel {
                            id: id.clone().into(),
                        },
                        window,
                        cx,
                    )
                })
            });
            parts.push(self.named(Some("On this phone".into()), false, rows));
        }
        let rest: Vec<Model> = offer
            .models
            .iter()
            .filter(|m| !m.ready())
            .cloned()
            .collect();
        if !rest.is_empty() {
            let can = offer.can("model-download");
            let rows = self.rows_island(rest.into_iter(), self.row_pad(), |m, _| {
                self.download_row(m, can, layer, cx)
            });
            parts.push(self.named(Some("Available to download".into()), false, rows));
        }
        parts.push(self.servers_link(layer, cx));
        parts
    }

    fn download_row(
        &self,
        m: Model,
        can: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let failed = m.state == "failed";
        let mut lines = self.model_lines(&m, failed.then(|| "Download failed".into()));
        if m.state == "downloading" {
            lines = lines.child(self.model_meter(m.progress.unwrap_or(0.0)));
        }
        let row = self
            .frame_lit(SharedString::from(format!("speech-{}", m.id)), false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(lines);
        if !can || m.state == "downloading" {
            return row;
        }
        let id = m.id.clone();
        row.child(
            self.button(
                SharedString::from(format!("download-{}", m.id)),
                if failed { "Try again" } else { "Download" },
                Fill::Control,
                layer.live(),
                cx,
                move |this, _, cx| this.dictation_fetch(id.clone(), false, cx),
            )
            .flex_none(),
        )
    }

    /// Order and servers: AI providers › Speech to text, their one home.
    /// Without AI providers in this Settings the row shows faint, with a
    /// line that says it comes with them, so it is never a dead link.
    fn servers_link(&self, layer: Layer, cx: &mut Context<Self>) -> Div {
        let row = self
            .row(
                "speech-servers",
                Some(Icon::Server),
                "Order and servers",
                Some("In AI providers › Speech to text".into()),
                (true, true),
            )
            .child(self.chevron());
        let built = cfg!(feature = "ai-providers");
        let row = if built {
            self.live(row, layer.live(), cx, |this, window, cx| {
                this.open(Screen::Ai(super::ai::AiScreen::Task(0)), window, cx)
            })
        } else {
            row.opacity(FAINT)
        };
        let part = self.named(Some("Servers".into()), false, self.group().child(row));
        if built {
            part
        } else {
            part.child(self.notice_row("Comes with AI providers."))
        }
    }

    pub(super) fn speech_model_screen(
        &self,
        id: &str,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        self.dictation_read(false, cx);
        let Some(offer) = self.dictation_offer().cloned() else {
            return vec![self.notice_row("Reading…")];
        };
        let Some(m) = offer.models.iter().find(|m| m.id == id).cloned() else {
            return vec![self.notice_row("This model is gone")];
        };
        let languages = if m.languages.is_empty() {
            "Many languages".to_owned()
        } else {
            m.languages
                .iter()
                .map(|t| language::speech_language_name(t))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut facts = vec![self.row(
            "speech-languages",
            None,
            "Languages",
            Some(languages.into()),
            (true, false),
        )];
        if let Some(size) = m.size {
            facts.push(
                self.row("speech-size", None, "Size", None, (false, false))
                    .child(self.value(speech::megabytes(size))),
            );
        }
        facts.push(
            self.row("speech-runs", None, "Runs on", None, (false, true))
                .child(self.value(if m.on_device {
                    "This phone"
                } else {
                    "A server"
                })),
        );
        let facts = self.rows_island(facts.into_iter(), self.row_pad(), |row, _| row);
        let mut parts = vec![self.named(None, true, facts)];
        let first = offer.first().is_some_and(|f| f.id == m.id);
        let use_row = if first {
            self.row(
                "speech-first",
                None,
                "Tried first",
                Some("Dictation starts with it".into()),
                (true, true),
            )
        } else {
            let (name, _) = offer.first().map(words).unwrap_or_default();
            let model = m.id.clone();
            let row = self.row(
                "speech-first",
                None,
                "Try this one first",
                (!name.is_empty()).then(|| format!("Instead of {name}").into()),
                (true, true),
            );
            self.live(row, layer.live() && m.ready(), cx, move |this, _, cx| {
                this.dictation_configure("model", model.clone(), cx)
            })
        };
        parts.push(self.group().child(use_row));
        // RemoveModel works on what the provider downloaded: a model it
        // can download (it has a size and the capability) can go.
        if m.ready() && m.size.is_some() && offer.can("model-download") {
            let (name, _) = words(&m);
            let size = m.size.map(speech::megabytes).unwrap_or_default();
            let id = m.id.clone();
            let remove = self.button(
                "speech-remove",
                "Remove",
                Fill::Danger,
                layer.live(),
                cx,
                move |this, _, cx| {
                    let id = id.clone();
                    this.show(
                        Dialog::Confirm {
                            title: format!("Remove {name}?").into(),
                            consequence: format!("It frees {size}. You can download it again.")
                                .into(),
                            action: "Remove",
                            confirm: std::rc::Rc::new(move |this, window, cx| {
                                this.dictation_fetch(id.clone(), true, cx);
                                let parent = Self::parent(&this.screen);
                                this.open_at(parent, true, window, cx);
                            }),
                        },
                        cx,
                    );
                },
            );
            parts.push(div().child(remove));
        }
        parts
    }
}
