//! Language and keyboard › Dictation, as the approved mock-up draws it
//! (option A): the keyboard's mic (`osk.dictation`), the language
//! dictation listens for, and Speech models, a screen of its own with one
//! screen per model. The values are the speech provider's, through
//! speech-v1 (`crate::speech`), read off the main thread and only while the
//! mic is on: the contract asks Denial not to wake the provider otherwise.
//! The order after the first model and the speech servers belong to AI
//! providers › Speech to text; the models screen links there.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use denial_look::words::fill;
use gpui::{Context, SharedString, Window, prelude::*};

use super::{Dialog, Screen, Settings};
use crate::catalog::{self, Item};
use crate::language;
use crate::speech::{self, Model, Offer, Reading};

/// The page reads again after this long while it shows.
const STALE: Duration = Duration::from_secs(2);
/// While a model downloads, its progress is read this often.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Dictation {
    reading: Option<Reading>,
    read_at: Cell<Option<Instant>>,
    /// Set while a progress read is scheduled, so only one runs.
    following: bool,
}

/// The words for a model: its name before the parenthesis, and the
/// parenthesis, or its one language, with its size.
pub(super) fn words(m: &Model) -> (String, String) {
    let (name, about) = speech::split_name(&m.name);
    let about = match about {
        Some(about) => capital(about),
        None => match m.languages.as_slice() {
            [] => "Many languages".to_owned(),
            [one] => language::speech_language_name(one).to_owned(),
            many => fill("{count} languages", &[("count", &many.len().to_string())]),
        },
    };
    let line = match m.size {
        Some(size) => format!("{about} · {}", speech::megabytes(size)),
        None => about,
    };
    (name.to_owned(), line)
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Settings {
    fn dictation_mic(&self) -> bool {
        catalog::find("language.dictation").is_some_and(|item| self.on(item))
    }

    pub(super) fn dictation_offer(&self) -> Option<&Offer> {
        match &self.dictation.reading {
            Some(Reading::Ready(offer)) => Some(offer),
            _ => None,
        }
    }

    /// Reads the provider when the mic is on and the last read is stale.
    pub(super) fn dictation_read(&self, force: bool, cx: &mut Context<Self>) {
        if !self.dictation_mic() {
            return;
        }
        let at = Instant::now();
        let fresh = self
            .dictation
            .read_at
            .get()
            .is_some_and(|t| at.duration_since(t) < STALE);
        if fresh && !force {
            return;
        }
        self.dictation.read_at.set(Some(at));
        let reading = cx.background_spawn(async { speech::read() });
        cx.spawn(async move |this, cx| {
            let reading = reading.await;
            let _ = this.update(cx, |this, cx| {
                if this.dictation.reading.as_ref() != Some(&reading) {
                    this.dictation.reading = Some(reading);
                    cx.notify();
                }
                this.dictation_follow(cx);
            });
        })
        .detach();
    }

    /// While a model downloads, reads again each second for its progress.
    fn dictation_follow(&mut self, cx: &mut Context<Self>) {
        let downloading = self
            .dictation_offer()
            .is_some_and(|o| o.models.iter().any(|m| m.state == "downloading"));
        if !downloading || self.dictation.following {
            return;
        }
        self.dictation.following = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PROGRESS_EVERY).await;
            let _ = this.update(cx, |this, cx| {
                this.dictation.following = false;
                this.dictation_read(true, cx);
            });
        })
        .detach();
    }

    /// Whether a dictation row shows faint: the mic is off, no provider is
    /// there, or (for the language) no model is ready.
    pub(super) fn dictation_held(&self, item: &Item) -> bool {
        match item.key {
            "language.dictationLanguage" => !self
                .dictation_offer()
                .is_some_and(|o| self.dictation_mic() && o.first().is_some()),
            "language.speechModels" => !self.dictation_mic() || self.dictation_offer().is_none(),
            _ => false,
        }
    }

    /// The line under Speech models: which model is tried first, or why
    /// there is none.
    pub(super) fn dictation_detail(&self, item: &Item) -> Option<SharedString> {
        if item.key != "language.speechModels" {
            return None;
        }
        if !self.dictation_mic() {
            return Some("Turn on the mic to see them".into());
        }
        Some(match &self.dictation.reading {
            None => "Reading…".into(),
            Some(Reading::Missing) => "Speech service not installed".into(),
            Some(Reading::Failed(_)) => "The speech service did not answer".into(),
            Some(Reading::Ready(offer)) => match offer.first() {
                Some(first) => {
                    let (name, _) = words(first);
                    fill("{name} is tried first", &[("name", &name)]).into()
                }
                None => "Download one to dictate".into(),
            },
        })
    }

    /// The values at the rows' ends: the language, and how many models
    /// are on this phone.
    pub(super) fn dictation_value(&self, key: &str) -> Option<SharedString> {
        let offer = self.dictation_offer();
        match key {
            "language.dictationLanguage" => Some(match offer {
                Some(o) if self.dictation_mic() && !o.default_language.is_empty() => {
                    language::speech_language_name(&o.default_language).into()
                }
                _ => SharedString::default(),
            }),
            "language.speechModels" => Some(match offer {
                Some(o) if self.dictation_mic() => {
                    match o.models.iter().filter(|m| m.ready()).count() {
                        0 => "None on this phone".into(),
                        n => fill("{count} on this phone", &[("count", &n.to_string())]).into(),
                    }
                }
                _ => SharedString::default(),
            }),
            _ => None,
        }
    }

    /// Dictation language: the provider's languages in a menu at the row.
    pub(super) fn choose_dictation_language(&mut self, cx: &mut Context<Self>) {
        let Some(offer) = self.dictation_offer().cloned() else {
            return;
        };
        let tags = offer.languages.clone();
        let picked = tags
            .iter()
            .position(|t| *t == offer.default_language)
            .unwrap_or(tags.len());
        self.show(
            Dialog::Pick {
                title: "Dictation language".into(),
                options: tags
                    .iter()
                    .map(|t| SharedString::from(language::speech_language_name(t).to_owned()))
                    .collect(),
                picked,
                pick: Rc::new(move |this, index, _, cx| {
                    if let Some(tag) = tags.get(index) {
                        this.dictation_configure("language", tag.clone(), cx);
                    }
                }),
            },
            cx,
        );
    }

    pub(super) fn dictation_configure(
        &mut self,
        key: &'static str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let doing = cx.background_spawn(async move { speech::configure(key, &value) });
        self.dictation_after(doing, "The speech service did not take the change", cx);
    }

    pub(super) fn dictation_fetch(&mut self, id: String, remove: bool, cx: &mut Context<Self>) {
        let doing = cx.background_spawn(async move { speech::fetch(&id, remove) });
        let why = if remove {
            "The model could not be removed"
        } else {
            "The download could not start"
        };
        self.dictation_after(doing, why, cx);
    }

    /// After a call: says `why` when it failed, and reads again.
    fn dictation_after(
        &mut self,
        doing: gpui::Task<speech::Result<()>>,
        why: &'static str,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let result = doing.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    eprintln!("settings: speech: {error}");
                    this.note(why, cx);
                }
                this.dictation_read(true, cx);
            });
        })
        .detach();
    }

    pub(super) fn open_speech_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dictation_offer().is_some() {
            self.open(Screen::SpeechModels, window, cx);
        }
    }

    pub(super) fn speech_model_title(&self, id: &str) -> SharedString {
        self.dictation_offer()
            .and_then(|o| o.models.iter().find(|m| m.id == id))
            .map_or_else(|| "Speech model".into(), |m| words(m).0.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(name: &str, languages: &[&str], size: Option<u64>) -> Model {
        Model {
            id: "m".into(),
            name: name.into(),
            languages: languages.iter().map(|l| (*l).to_owned()).collect(),
            state: "ready".into(),
            size,
            progress: None,
            on_device: true,
        }
    }

    #[test]
    fn a_model_reads_as_the_mock_up_draws_it() {
        let parakeet = model(
            "Parakeet TDT 0.6B v3 (25 European languages)",
            &["en", "de"],
            Some(488_251_891),
        );
        assert_eq!(
            words(&parakeet),
            (
                "Parakeet TDT 0.6B v3".into(),
                "25 European languages · 488 MB".into()
            )
        );
        let vosk = model("Vosk Small German", &["de"], Some(46_499_967));
        assert_eq!(words(&vosk).1, "Deutsch · 46 MB");
        let moonshine = model("Moonshine Medium (English, streaming)", &["en"], None);
        assert_eq!(words(&moonshine).1, "English, streaming");
        let whisper = model("Whisper Base", &[], None);
        assert_eq!(words(&whisper).1, "Many languages");
    }

    #[test]
    fn the_section_is_on_the_language_page() {
        let page = catalog::page("language").expect("language page");
        let crate::catalog::Content::Settings(sections) = page.content else {
            panic!("language page is a settings page");
        };
        let dictation = sections
            .iter()
            .find(|s| s.title == Some("Dictation"))
            .expect("Dictation section");
        let keys: Vec<&str> = dictation.items.iter().map(|i| i.key).collect();
        assert_eq!(
            keys,
            [
                "language.dictation",
                "language.dictationLanguage",
                "language.speechModels"
            ]
        );
        assert!(matches!(
            dictation.items[0].source,
            crate::catalog::Source::Denial("osk.dictation")
        ));
    }
}
