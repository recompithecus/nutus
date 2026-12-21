//! Settings › Privacy's private details: What to look for's count and
//! kinds, the notes under the islands, and Recent, the last checks of
//! pictures with why one was skipped. Recent is read from the record the
//! check keeps in the runtime folder (`denial_privacy::recent`), off the
//! main thread, again when the page is drawn and the last read is older
//! than `STALE`.

use std::cell::Cell;
use std::time::{Duration, Instant};

use denial_look_gpui::{say, solid};
use denial_privacy::recent::{Entry, Recent};
use denial_privacy::settings::{Detail, Settings as Chosen};
use denial_privacy::words;
use gpui::{Context, Div, SharedString, Window, div, prelude::*, px};

use super::parts::ROW_PAD;
use super::{Layer, Screen, Settings};
use crate::catalog::{self, Item, Section};
use crate::clock;

/// Recent is read again after this long.
const STALE: Duration = Duration::from_secs(2);
/// Recent shows this many checks.
const SHOWN: usize = 5;

#[derive(Default)]
pub(super) struct PrivacyState {
    recent: Vec<Entry>,
    read_at: Cell<Option<Instant>>,
}

impl Settings {
    /// What the user chose, from Denial's document as Settings has it.
    fn chosen(&self) -> Chosen {
        self.denial.document.as_ref().map_or_else(Chosen::default, Chosen::from_document)
    }

    /// Privacy: its sections, the note under them, then Recent.
    pub(super) fn privacy_page(&self, sections: &'static [Section], layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        self.read_recent(cx);
        let mut parts = self.page(sections, layer, cx);
        parts.push(self.note_under(catalog::privacy::PRIVACY_NOTE));
        if !self.privacy.recent.is_empty() {
            let twenty_four = catalog::find("time.24").is_some_and(|item| self.on(item));
            parts.push(self.chip_row("Recent"));
            parts.push(self.rows_island(self.privacy.recent.iter().take(SHOWN).enumerate(), ROW_PAD, |(ix, entry), ends| {
                let (title, line) = entry.words();
                let at = clock::time_text(&clock::local((entry.at_ms / 1000) as libc::time_t), twenty_four);
                self.row(("privacy-recent", ix), None, format!("{at} · {title}"), (!line.is_empty()).then(|| line.into()), ends)
            }));
        }
        parts
    }

    /// What to look for: its switches, then the note.
    pub(super) fn look_for_page(&self, sections: &'static [Section], layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        let mut parts = self.page(sections, layer, cx);
        parts.push(self.note_under(catalog::privacy::LOOK_FOR_NOTE));
        parts
    }

    /// A note under an island, in the secondary colour.
    fn note_under(&self, text: &'static str) -> Div {
        div().px(px(ROW_PAD)).pt(px(2.)).text_size(px(14.)).text_color(solid(self.look.palette.secondary)).child(say(text))
    }

    /// Reads Recent again when it is stale, off the main thread.
    fn read_recent(&self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.privacy.read_at.get().is_some_and(|at| now.duration_since(at) < STALE) {
            return;
        }
        self.privacy.read_at.set(Some(now));
        let read = cx.background_spawn(async move { Recent::default_path().map(|path| Recent::load(&path)).unwrap_or_default() });
        cx.spawn(async move |this, cx| {
            let recent = read.await;
            let _ = this.update(cx, |this, cx| {
                let entries: Vec<Entry> = recent.entries.into_iter().collect();
                if entries != this.privacy.recent {
                    this.privacy.recent = entries;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// What to look for's line: "Emails, phone numbers, cards and 3 more".
    pub(super) fn privacy_shown(&self, item: &Item) -> Option<SharedString> {
        (item.key == "privacy.lookFor").then(|| words::kinds_summary(&self.chosen()).into())
    }

    /// What to look for's value at its end: "6 of 7".
    pub(super) fn privacy_end(&self, item: &Item) -> Option<SharedString> {
        (item.key == "privacy.lookFor").then(|| format!("{} of {}", self.chosen().kinds_on(), Detail::ALL.len()).into())
    }

    /// What to look for opens its page; true when the row was Privacy's.
    pub(super) fn privacy_open(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if item.key != "privacy.lookFor" {
            return false;
        }
        self.open(Screen::Page(&catalog::privacy::LOOK_FOR), window, cx);
        true
    }
}
