//! Settings › AI providers: the providers and the tasks (`list`), one
//! task's order, limit, contexts and Recent (`task`), one provider
//! (`provider`) and Add provider (`add`), as the approved mock draws them.
//! The data is Phonewave's `denial-ai-providers` (`crate::ai`), built with
//! the `ai-providers` feature only; without it the page says so. This file
//! holds the screens' names and the one place the feature is wired.

#[cfg(feature = "ai-providers")]
mod add;
#[cfg(feature = "ai-providers")]
mod drag;
#[cfg(feature = "ai-providers")]
mod list;
#[cfg(feature = "ai-providers")]
mod provider;
#[cfg(feature = "ai-providers")]
mod state;
#[cfg(feature = "ai-providers")]
mod task;

use gpui::SharedString;
#[cfg(not(feature = "ai-providers"))]
use gpui::{AnyElement, Context, Div};

use super::Screen;
#[cfg(not(feature = "ai-providers"))]
use super::{Layer, Settings};
use crate::catalog;

#[cfg(feature = "ai-providers")]
pub(super) use state::Ai;

/// Without the feature there is nothing to keep.
#[cfg(not(feature = "ai-providers"))]
#[derive(Default)]
pub(super) struct Ai;

#[cfg(not(feature = "ai-providers"))]
impl Ai {
    pub(super) fn new(_: &denial_look::Look, _: &mut Context<Settings>) -> Self {
        Self
    }
}

/// The screens under AI providers. A task is its place in `crate::ai::view::TASKS`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "ai-providers"), allow(dead_code))]
pub(super) enum AiScreen {
    Task(usize),
    /// A task's context's limit: This phone, Your devices or Cloud.
    Context(usize),
    Provider(SharedString),
    Add,
}

impl AiScreen {
    pub(super) fn key(&self) -> &'static str {
        match self {
            AiScreen::Task(_) => "ai-task",
            AiScreen::Context(_) => "ai-context",
            AiScreen::Provider(_) => "ai-provider",
            AiScreen::Add => "ai-add",
        }
    }

    /// A screen other programs open by name: `ai-task:<n>`, `ai-context:<n>`,
    /// `ai-provider:<id>`, `ai-add`.
    pub(super) fn named(id: &str) -> Option<Self> {
        let number = |s: &str| s.parse::<usize>().ok().filter(|n| *n < 8);
        if let Some(n) = id.strip_prefix("ai-task:") {
            return number(n).map(AiScreen::Task);
        }
        if let Some(n) = id.strip_prefix("ai-context:") {
            return number(n).map(AiScreen::Context);
        }
        if let Some(p) = id.strip_prefix("ai-provider:") {
            let ok = !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
            return ok.then(|| AiScreen::Provider(p.to_owned().into()));
        }
        (id == "ai-add").then_some(AiScreen::Add)
    }

    pub(super) fn parent(&self) -> Screen {
        match self {
            AiScreen::Context(task) => Screen::Ai(AiScreen::Task(*task)),
            _ => catalog::page("ai-providers").map_or(Screen::Home, Screen::Page),
        }
    }
}

#[cfg(not(feature = "ai-providers"))]
impl Settings {
    pub(super) fn ai_page(&self, _: Layer, _: &mut Context<Self>) -> Vec<Div> {
        vec![self.notice_row(
            "AI providers are not built into this Settings. It needs the ai-providers feature.",
        )]
    }

    pub(super) fn ai_screen(&self, _: &AiScreen, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        self.ai_page(layer, cx)
    }

    pub(super) fn ai_title(&self, _: &AiScreen) -> SharedString {
        "AI providers".into()
    }

    pub(super) fn ai_top_action(
        &self,
        _: &AiScreen,
        _: Layer,
        _: &mut Context<Self>,
    ) -> Option<AnyElement> {
        None
    }
}
