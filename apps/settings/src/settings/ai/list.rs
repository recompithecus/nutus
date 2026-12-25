//! AI providers: the providers, each with where it sends data and what is
//! live about it, Add provider; the tasks, each with who answers first; and
//! one link to the keyring's own page, Lock screen and security › Keyring.

use denial_ai_providers::{Capability, Reach};
use denial_look_gpui::Icon;
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*, px};

use super::super::{Layer, Screen, Settings};
use super::AiScreen;
use crate::ai::view::{self, TASKS};
use crate::keyring::State;

/// The glyph that says where a provider sends data.
pub(super) fn reach_glyph(reach: Reach) -> Icon {
    match reach {
        Reach::Phone => Icon::Device,
        Reach::Devices => Icon::Server,
        Reach::Cloud => Icon::Cloud,
    }
}

pub(super) fn task_glyph(task: Capability) -> Icon {
    match task {
        Capability::Speech => Icon::Microphone,
        Capability::Ocr => Icon::Scan,
        Capability::PrivateDetails => Icon::PrivateDetails,
        Capability::Assistant => Icon::Message,
        Capability::PhotoSearch => Icon::Photos,
        Capability::Translation => Icon::Language,
        Capability::NoiseRemoval => Icon::Wave,
        Capability::ScanCleanup => Icon::ScanCleanup,
    }
}

impl Settings {
    /// A row's lines: its detail in the quiet ink, then a live status one
    /// ink step up, as the mock draws "Unreachable since 10:41".
    pub(super) fn lines(&self, detail: Option<String>, status: Option<String>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_line)))
            .children(detail.map(|d| self.body_text(d, self.ink3())))
            .children(status.map(|s| self.body_text(s, self.ink2())))
    }

    /// A row with a glyph on the first line, a title and its lines.
    pub(super) fn ai_row(
        &self,
        id: impl Into<gpui::ElementId>,
        glyph: Option<Icon>,
        title: impl Into<SharedString>,
        detail: Option<String>,
        status: Option<String>,
    ) -> Stateful<Div> {
        self.ai_row_faint(id, glyph, title, detail, status, false)
    }

    /// `ai_row`, its glyph and words faint when `faint`: skipped without
    /// trying. What the caller adds at its end (Unlock, the grip) stays
    /// at full strength.
    pub(super) fn ai_row_faint(
        &self,
        id: impl Into<gpui::ElementId>,
        glyph: Option<Icon>,
        title: impl Into<SharedString>,
        detail: Option<String>,
        status: Option<String>,
        faint: bool,
    ) -> Stateful<Div> {
        let opacity = if faint {
            self.theme().states.disabled
        } else {
            1.0
        };
        self.frame_lit(id, false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .children(glyph.map(|glyph| {
                self.tile(glyph, self.tile_size())
                    .self_start()
                    .opacity(opacity)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(self.m(self.theme().space.gap_line)))
                    .opacity(opacity)
                    .child(self.title_text(title))
                    .child(self.lines(detail, status)),
            )
    }

    pub(in crate::settings) fn ai_page(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        self.ai_refresh(false, cx);
        let read = &self.ai.read;
        let live = layer.live();
        let mut parts = Vec::new();
        if let Some(error) = &read.error {
            parts.push(self.notice_row(format!("The providers file was not read: {error}")));
        }
        let mut rows: Vec<AnyElement> = read
            .providers
            .iter()
            .map(|p| {
                let id: SharedString = p.id.clone().into();
                let row = self
                    .ai_row(
                        SharedString::from(format!("ai-provider-{}", p.id)),
                        Some(reach_glyph(p.reach)),
                        p.name.clone(),
                        Some(p.line.clone()),
                        p.status.clone(),
                    )
                    .child(self.chevron());
                self.live(row, live, cx, move |this, window, cx| {
                    this.open(Screen::Ai(AiScreen::Provider(id.clone())), window, cx)
                })
                .into_any_element()
            })
            .collect();
        let add = self.ai_row("ai-add", Some(Icon::Plus), "Add provider", None, None);
        rows.push(
            self.live(add, live, cx, |this, window, cx| this.open_add(window, cx))
                .into_any_element(),
        );
        parts.push(self.named(Some("Providers".into()), true, self.stack(rows)));
        let tasks: Vec<AnyElement> = read
            .tasks
            .iter()
            .map(|t| {
                let index = TASKS.iter().position(|x| *x == t.task).unwrap_or(0);
                let row = self
                    .ai_row(
                        ("ai-task", index),
                        Some(task_glyph(t.task)),
                        t.name,
                        Some(t.summary.clone()),
                        None,
                    )
                    .child(self.chevron());
                self.live(row, live, cx, move |this, window, cx| {
                    this.open(Screen::Ai(AiScreen::Task(index)), window, cx)
                })
                .into_any_element()
            })
            .collect();
        parts.push(self.named(Some("Tasks".into()), false, self.stack(tasks)));
        let locked = read.keyring != Some(State::Unlocked);
        let state = match read.keyring {
            Some(State::Unlocked) => "Unlocked",
            Some(State::Locked) => "Locked",
            Some(State::Missing) => "Not created",
            _ => "Unavailable",
        };
        let ring = self
            .ai_row(
                "ai-keyring",
                Some(if locked { Icon::Lock } else { Icon::Unlock }),
                "Keyring",
                Some("In Lock screen and security".into()),
                None,
            )
            .child(self.value(state))
            .child(self.chevron());
        let ring = self.live(ring, live, cx, |this, window, cx| {
            this.open(Screen::Keyring, window, cx)
        });
        parts.push(self.named(Some("Keys".into()), false, self.group().child(ring)));
        parts
    }

    /// Rows in a group, divided where the theme divides rows.
    pub(super) fn stack(&self, rows: Vec<AnyElement>) -> Div {
        let indent = self.row_indent();
        rows.into_iter()
            .enumerate()
            .fold(self.group(), |group, (ix, row)| {
                group
                    .when(ix > 0, |group| group.child(self.separator(indent)))
                    .child(row)
            })
    }

    pub(in crate::settings) fn ai_title(&self, screen: &AiScreen) -> SharedString {
        match screen {
            AiScreen::Task(task) | AiScreen::Context(task) => {
                let task = TASKS.get(*task).copied().unwrap_or(Capability::Speech);
                if matches!(screen, AiScreen::Context(_)) {
                    match task {
                        Capability::Speech => "Password fields".into(),
                        _ => "Markup redact".into(),
                    }
                } else {
                    view::task_name(task).into()
                }
            }
            AiScreen::Provider(id) => self
                .ai
                .read
                .providers
                .iter()
                .find(|p| p.id == id.as_ref())
                .map(|p| p.name.clone().into())
                .unwrap_or_else(|| id.clone()),
            AiScreen::Add => "Add provider".into(),
        }
    }

    pub(in crate::settings) fn ai_screen(
        &self,
        screen: &AiScreen,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        self.ai_refresh(false, cx);
        match screen {
            AiScreen::Task(task) => self.task_screen(*task, layer, cx),
            AiScreen::Context(task) => self.context_screen(*task, layer, cx),
            AiScreen::Provider(id) => self.provider_screen(id, layer, cx),
            AiScreen::Add => self.add_screen(layer, cx),
        }
    }

    pub(in crate::settings) fn ai_top_action(
        &self,
        screen: &AiScreen,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match screen {
            AiScreen::Add => Some(self.add_action(layer, cx)),
            _ => None,
        }
    }
}
