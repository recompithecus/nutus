//! One task: who uses it, its order with a grip on every route (routes that
//! cannot run, are not allowed or wait for the keyring stay in place, faint,
//! with the reason and their one action), where its data may go and its
//! contexts, Recent, and Reset to suggested order. A context's own screen
//! picks its limit; widening it asks first, Cancel the default.

use std::rc::Rc;

use denial_ai_providers::{Capability, Context as Ctx, Reach};
use denial_look_gpui::{Icon, shadow};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};

use super::super::state::Dialog;
use super::super::{Layer, Screen, Settings};
use super::AiScreen;
use super::drag::{Middles, moved};
use super::list::reach_glyph;
use crate::ai::view::{self, Action, TASKS};

const REACHES: [Reach; 3] = [Reach::Phone, Reach::Devices, Reach::Cloud];
const REACH_NAMES: &[&str] = &["This phone", "Your devices", "Cloud"];

fn task_at(index: usize) -> Capability {
    TASKS.get(index).copied().unwrap_or(Capability::Speech)
}

impl Settings {
    pub(super) fn task_screen(
        &self,
        index: usize,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let task = task_at(index);
        let live = layer.live();
        let mut parts = vec![self.ai_note(view::used_by(task))];
        let Some(page) = self.ai.read.pages.get(&task) else {
            parts.push(self.notice_row("Reading…"));
            return parts;
        };
        if page.only_here {
            let rows = page.rows.iter().take(1).map(|r| {
                self.ai_row(
                    "ai-route-0",
                    Some(reach_glyph(r.reach)),
                    r.name.clone(),
                    r.model_line.clone(),
                    None,
                )
                .into_any_element()
            });
            parts.push(self.named(Some("Runs on".into()), false, self.stack(rows.collect())));
            parts.push(self.ai_note("Only this phone can do this. It works on live sound, and a round trip to another device takes longer than a frame of audio."));
            return parts;
        }
        let middles: Middles = Default::default();
        let drag = self.ai.drag.as_ref().filter(|d| d.task == index);
        let rows: Vec<AnyElement> = page
            .rows
            .iter()
            .enumerate()
            .map(|(ix, r)| {
                let lifted = drag.filter(|d| d.from == ix).map(|d| d.dy);
                let action = r.action.map(|Action::Unlock| {
                    self.small_button(("ai-unlock", ix), "Unlock", live, cx, |this, _, cx| {
                        this.keyring_unlock(cx)
                    })
                });
                let grip = div()
                    .relative()
                    .flex_none()
                    .size(px(self.m(self.theme().sizes.target)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(denial_look_gpui::icon(
                        Icon::Grip,
                        px(self.icon_size()),
                        self.ink3(),
                    ))
                    .when(live, |grip| {
                        grip.child(self.grip_input(
                            ("ai-grip", ix).into(),
                            index,
                            ix,
                            middles.clone(),
                            cx,
                        ))
                    });
                let row = self
                    .ai_row_faint(
                        ("ai-route", ix),
                        Some(reach_glyph(r.reach)),
                        r.name.clone(),
                        r.model_line.clone(),
                        r.status.clone(),
                        r.faint,
                    )
                    .relative()
                    .child(self.middle_probe(middles.clone(), ix))
                    .children(action)
                    .child(grip);
                match lifted {
                    Some(dy) => row
                        .top(px(dy))
                        .bg(denial_look_gpui::control_fill(&self.look))
                        .rounded(px(self.group_corner()))
                        .shadow(shadow(&self.look))
                        .into_any_element(),
                    None => row.into_any_element(),
                }
            })
            .collect();
        parts.push(self.named(Some("Tried in this order".into()), false, self.stack(rows)));
        let picked = REACHES.iter().position(|r| *r == page.limit).unwrap_or(1);
        let limit = self.segmented(
            REACH_NAMES,
            picked,
            live,
            cx,
            Rc::new(move |this, picked, _, cx| {
                let reach = REACHES[picked.min(2)];
                this.ai_edit(cx, move |doc, _| doc.set_ceiling(task, reach));
            }),
        );
        parts.push(
            self.named(
                Some("Where data may go".into()),
                false,
                self.group()
                    .child(self.frame_lit("ai-limit", false).child(limit)),
            ),
        );
        if !page.contexts.is_empty() {
            let rows = page.contexts.iter().map(|c| {
                let row = self
                    .ai_row(
                        ("ai-context", index),
                        None,
                        c.name,
                        Some(c.line.clone()),
                        None,
                    )
                    .child(self.value(view::reach_name(c.value)))
                    .child(self.chevron());
                self.live(row, live, cx, move |this, window, cx| {
                    this.open(Screen::Ai(AiScreen::Context(index)), window, cx)
                })
                .into_any_element()
            });
            parts.push(self.stack(rows.collect()));
        }
        if !page.recent.is_empty() {
            let rows = page.recent.iter().take(10).enumerate().map(|(ix, r)| {
                self.ai_row(
                    ("ai-recent", ix),
                    None,
                    r.title.clone(),
                    Some(r.line.clone()),
                    None,
                )
                .into_any_element()
            });
            parts.push(self.named(Some("Recent".into()), false, self.stack(rows.collect())));
        }
        let reset = self.ai_row("ai-reset", None, "Reset to suggested order", None, None);
        let reset = self.live(reset, live, cx, move |this, _, cx| {
            this.ai_edit(cx, move |doc, _| doc.reset_order(task));
        });
        parts.push(self.group().mt(px(self.gap())).child(reset));
        parts
    }

    /// A quiet sentence under the title or an island.
    pub(super) fn ai_note(&self, text: impl Into<SharedString>) -> Div {
        self.body_text(text, self.ink3()).px(px(self.row_pad()))
    }

    /// A small button at a row's end: Unlock, Test.
    pub(super) fn small_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut gpui::Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        div()
            .flex_none()
            .child(
                self.button(
                    id,
                    label,
                    crate::settings::parts::Fill::Control,
                    live,
                    cx,
                    action,
                )
                .flex_none(),
            )
            .into_any_element()
    }

    /// Saves a dragged order.
    pub(super) fn reorder(&mut self, index: usize, from: usize, to: usize, cx: &mut Context<Self>) {
        let task = task_at(index);
        let Some(page) = self.ai.read.pages.get(&task) else {
            return;
        };
        let order: Vec<(String, String)> = page
            .rows
            .iter()
            .map(|r| (r.provider.clone(), r.model.clone()))
            .collect();
        let order = moved(&order, from, to);
        // Shown at once; the file follows.
        if let Some(page) = self.ai.read.pages.get_mut(&task) {
            page.rows = moved(&page.rows, from, to);
        }
        self.ai_edit(cx, move |doc, registry| {
            doc.set_order(task, &order, registry)
        });
    }

    /// A context's limit: three rows, the picked one ticked. Cloud is faint
    /// while the task stays lower: the narrower of the two applies.
    pub(super) fn context_screen(
        &self,
        index: usize,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let task = task_at(index);
        let Some(page) = self.ai.read.pages.get(&task) else {
            return vec![self.notice_row("Reading…")];
        };
        let Some(context) = page.contexts.first().cloned() else {
            return Vec::new();
        };
        let about = match context.context {
            Ctx::PasswordField => {
                "Where words you dictate into password fields may go. The keyboard tells Speech to text when a field is a password field."
            }
            Ctx::MarkupRedact => {
                "Where screenshots may go when Markup reads them to find what to hide."
            }
        };
        let devices = self
            .ai
            .read
            .providers
            .iter()
            .filter(|p| p.reach == Reach::Devices)
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
            .join(", ");
        let live = layer.live();
        let rows = REACHES.iter().enumerate().map(|(ix, &reach)| {
            let above = reach > page.limit;
            let line = match reach {
                Reach::Phone => "The default".to_owned(),
                _ if above => format!(
                    "{} stays on {}; raise it to {} first",
                    view::task_name(task),
                    view::reach_name(page.limit).to_lowercase(),
                    view::reach_name(reach)
                ),
                Reach::Devices if !devices.is_empty() => format!("{devices}, over Tailscale"),
                Reach::Devices => "A server of your own, over Tailscale".to_owned(),
                Reach::Cloud => "Any provider in the cloud".to_owned(),
            };
            let row = self
                .ai_row(
                    ("ai-reach", ix),
                    None,
                    view::reach_name(reach),
                    Some(line),
                    None,
                )
                .when(above, |row| row.opacity(self.theme().states.disabled))
                .when(reach == context.value, |row| {
                    row.child(denial_look_gpui::icon(
                        Icon::Check,
                        px(self.icon_size()),
                        self.ink2(),
                    ))
                });
            let context = context.context;
            let widening = reach > context_value(page, context);
            self.live(row, live && !above, cx, move |this, _, cx| {
                if widening {
                    this.ask_widen(task, context, reach, cx);
                } else {
                    this.ai_edit(cx, move |doc, _| doc.set_context(task, context, reach));
                }
            })
            .into_any_element()
        });
        vec![self.ai_note(about), self.stack(rows.collect())]
    }

    /// Widening a context asks first: it names what leaves the phone and
    /// where it goes. Cancel is the default; narrowing asks nothing.
    fn ask_widen(&mut self, task: Capability, context: Ctx, reach: Reach, cx: &mut Context<Self>) {
        let devices = self
            .ai
            .read
            .providers
            .iter()
            .filter(|p| p.reach == reach)
            .map(|p| p.name.clone())
            .next()
            .unwrap_or_else(|| view::reach_name(reach).to_lowercase());
        let (title, consequence) = match (context, reach) {
            (Ctx::PasswordField, Reach::Devices) => (
                "Send dictated passwords to your devices?".to_owned(),
                format!("Passwords you dictate will be sent to {devices} to turn into text. Anyone who can read {devices} or its logs could read them."),
            ),
            (Ctx::PasswordField, _) => (
                "Send dictated passwords to the cloud?".to_owned(),
                "Passwords you dictate will be sent to a cloud provider to turn into text. The provider and anyone who can read its logs could read them.".to_owned(),
            ),
            (Ctx::MarkupRedact, Reach::Devices) => (
                "Send screenshots to your devices?".to_owned(),
                format!("Screenshots Markup checks will be sent to {devices} to read. Anyone who can read {devices} or its logs could see them."),
            ),
            (Ctx::MarkupRedact, _) => (
                "Send screenshots to the cloud?".to_owned(),
                "Screenshots Markup checks will be sent to a cloud provider to read. The provider and anyone who can read its logs could see them.".to_owned(),
            ),
        };
        let action = match reach {
            Reach::Cloud => "Send to the cloud",
            _ => "Send to your devices",
        };
        self.show(
            Dialog::Widen {
                title: title.into(),
                consequence: consequence.into(),
                action,
                confirm: Rc::new(move |this, _, cx| {
                    this.ai_edit(cx, move |doc, _| doc.set_context(task, context, reach));
                }),
            },
            cx,
        );
    }
}

fn context_value(page: &view::TaskPage, context: Ctx) -> Reach {
    page.contexts
        .iter()
        .find(|c| c.context == context)
        .map_or(Reach::Phone, |c| c.value)
}
