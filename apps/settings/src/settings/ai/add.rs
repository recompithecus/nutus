//! Add provider: address, key and name; Test connection; what the test
//! found and where data goes; "Use it for", one switch per task the
//! provider has a model for. Add, in the top bar, saves the key in the
//! keyring (creating or unlocking it through the prompter) and the
//! provider, with only the key's reference, in the providers file. A task
//! ticked whose limit is below the provider's reach is raised, and the
//! note says so.

use denial_ai_providers::{Capability, Reach};
use denial_look_gpui::Icon;
use gpui::{AnyElement, Context, Div, Window, div, prelude::*, px};

use super::super::{Layer, Settings};
use super::list::task_glyph;
use crate::ai::doc;
use crate::ai::probe::{self, Probe};
use crate::ai::view;

/// The tasks an OpenAI-compatible provider can serve, and the model each
/// takes from what the provider offers: the first whose name fits.
fn suggested(models: &[String]) -> Vec<(Capability, String)> {
    // The first word that any model has wins: words go from best to worst.
    let find = |words: &[&str]| {
        words
            .iter()
            .find_map(|w| models.iter().find(|m| m.to_lowercase().contains(w)))
            .cloned()
    };
    let chat = find(&[
        "gpt-5-mini",
        "gpt-4o-mini",
        "gpt",
        "qwen",
        "llama",
        "mistral",
        "chat",
    ]);
    let speech = find(&["transcribe", "whisper"]);
    let mut tasks = Vec::new();
    if let Some(chat) = &chat {
        tasks.push((Capability::Assistant, chat.clone()));
    }
    if let Some(speech) = speech {
        tasks.push((Capability::Speech, speech));
    }
    if let Some(chat) = chat {
        tasks.push((Capability::Translation, chat.clone()));
        tasks.push((Capability::Ocr, chat));
    }
    tasks
}

/// An id for a new provider from its name: lower case, dashes, unique.
pub(super) fn slug(name: &str, taken: &[String]) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() || base.starts_with("phone") {
        "provider".to_owned()
    } else {
        base
    };
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

impl Settings {
    pub(super) fn open_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.ai.form;
        for field in [&form.address, &form.key, &form.name] {
            field.update(cx, |field, cx| field.clear(cx));
        }
        form.probe = None;
        form.use_for.clear();
        form.error = None;
        form.adding = false;
        self.open(super::super::Screen::Ai(super::AiScreen::Add), window, cx);
    }

    fn ai_field(
        &self,
        label: &'static str,
        field: &gpui::Entity<denial_look_gpui::input::TextInput>,
        detail: Option<&'static str>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_line)))
            .px(px(self.row_pad()))
            .py(px(self.m(self.theme().space.inset_y)))
            .child(self.title_text(label))
            .child(div().flex().child(self.field(div(), field)))
            .children(detail.map(|d| self.body_text(d, self.ink3())))
    }

    pub(super) fn add_screen(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        let form = &self.ai.form;
        let live = layer.live();
        let keyring_note = match self.ai.read.keyring {
            Some(crate::keyring::State::Locked) => {
                "Your keyring is locked. Add asks for its password."
            }
            Some(crate::keyring::State::Missing) => "You have no keyring yet. Add creates one.",
            _ => "Saved in your keyring, never in a settings file",
        };
        let fields = self
            .group()
            .child(self.ai_field("Address", &form.address, None))
            .child(self.ai_field("Key", &form.key, Some(keyring_note)))
            .child(self.ai_field("Name", &form.name, None));
        let address = form.address.read(cx).text().trim().to_owned();
        let can_test = live && !form.testing && probe::reach(&address).is_some();
        let test = self.button(
            "ai-test-connection",
            if form.testing {
                "Testing…"
            } else {
                "Test connection"
            },
            crate::settings::parts::Fill::Control,
            can_test,
            cx,
            |this, _, cx| this.test_form(cx),
        );
        let mut parts = vec![fields, div().flex().child(test)];
        if let Some(error) = &form.error {
            parts.push(self.notice_row(error.clone()));
        }
        let Some(found) = &form.probe else {
            return parts;
        };
        let keyed = !form.key.read(cx).text().trim().is_empty();
        let (title, line, good) = found.words(keyed);
        let glyph = if good {
            Icon::Check
        } else if matches!(found, Probe::Refused { .. }) {
            Icon::Key
        } else {
            Icon::Server
        };
        let mut result: Vec<AnyElement> = vec![
            self.ai_row("ai-found", Some(glyph), title, None, Some(line))
                .into_any_element(),
        ];
        let reach = form.reach.unwrap_or(Reach::Cloud);
        if good {
            let on_tailnet = if reach == Reach::Devices {
                "On your Tailscale network"
            } else {
                "Not on your Tailscale network"
            };
            result.push(
                self.ai_row(
                    "ai-found-reach",
                    None,
                    "Where data goes",
                    Some(on_tailnet.into()),
                    None,
                )
                .child(self.value(view::reach_name(reach)))
                .into_any_element(),
            );
        }
        parts.push(self.stack(result));
        if !good || form.use_for.is_empty() {
            return parts;
        }
        let rows: Vec<AnyElement> = form
            .use_for
            .iter()
            .enumerate()
            .map(|(ix, (task, model, on))| {
                let row = self
                    .ai_row(
                        ("ai-use", ix),
                        Some(task_glyph(*task)),
                        view::task_name(*task),
                        Some(model.clone()),
                        None,
                    )
                    .child(self.toggle(*on));
                self.live(row, live, cx, move |this, _, cx| {
                    if let Some(entry) = this.ai.form.use_for.get_mut(ix) {
                        entry.2 = !entry.2;
                    }
                    cx.notify();
                })
                .into_any_element()
            })
            .collect();
        parts.push(self.named(Some("Use it for".into()), false, self.stack(rows)));
        parts.push(self.ai_note(self.use_for_note(reach)));
        parts
    }

    /// What Add will do to the ticked tasks' limits, and to the others.
    fn use_for_note(&self, reach: Reach) -> String {
        let ticked: Vec<Capability> = self
            .ai
            .form
            .use_for
            .iter()
            .filter(|e| e.2)
            .map(|e| e.0)
            .collect();
        if ticked.is_empty() {
            return "Nothing will use it yet. Tick a task, or add it to a task's order later."
                .into();
        }
        let raised: Vec<&str> = ticked
            .iter()
            .filter(|t| {
                self.ai
                    .read
                    .pages
                    .get(t)
                    .is_some_and(|page| page.limit < reach)
            })
            .map(|t| view::task_name(*t))
            .collect();
        let place = "gets this provider at the end of its order";
        match (raised.as_slice(), reach) {
            ([], _) => format!("Each task you ticked {place}. Other tasks stay as they are."),
            ([one], Reach::Cloud) => format!(
                "{one} will be allowed to use the cloud, and {place}. Other tasks stay as they are."
            ),
            (many, Reach::Cloud) => format!(
                "{} will be allowed to use the cloud; each {place}. Other tasks stay as they are.",
                many.join(", ")
            ),
            _ => format!("Each task you ticked {place}. Other tasks stay as they are."),
        }
    }

    fn test_form(&mut self, cx: &mut Context<Self>) {
        let form = &mut self.ai.form;
        let address = form.address.read(cx).text().trim().to_owned();
        let key = form.key.read(cx).text().trim().to_owned();
        form.testing = true;
        form.probe = None;
        form.reach = probe::reach(&address);
        if form.name.read(cx).text().trim().is_empty() {
            let host = probe::host(&address);
            let name = host.split('.').next().unwrap_or(&host).to_owned();
            form.name.update(cx, |field, cx| field.set_text(name, cx));
        }
        cx.notify();
        let testing = cx.background_spawn(async move {
            probe::run(&address, Some(key.as_str()).filter(|k| !k.is_empty()))
        });
        cx.spawn(async move |this, cx| {
            let found = testing.await;
            let _ = this.update(cx, |this, cx| {
                let form = &mut this.ai.form;
                form.testing = false;
                form.use_for = match &found {
                    Probe::Reached { models, .. } => suggested(models)
                        .into_iter()
                        .enumerate()
                        .map(|(ix, (task, model))| (task, model, ix == 0))
                        .collect(),
                    _ => Vec::new(),
                };
                form.probe = Some(found);
                cx.notify();
            });
        })
        .detach();
    }

    /// Add, in the top bar: live once a test reached the provider.
    pub(super) fn add_action(&self, layer: Layer, cx: &mut Context<Self>) -> AnyElement {
        let form = &self.ai.form;
        let ready =
            layer.live() && !form.adding && matches!(form.probe, Some(Probe::Reached { .. }));
        let label = if form.adding { "Adding…" } else { "Add" };
        div()
            .flex_none()
            .child(self.button(
                "ai-add-provider",
                label,
                crate::settings::parts::Fill::Control,
                ready,
                cx,
                |this, window, cx| this.add_provider(window, cx),
            ))
            .into_any_element()
    }

    /// Saves the key (only its reference reaches the file), then the
    /// provider and the ticked tasks.
    fn add_provider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.ai.form;
        let address = form.address.read(cx).text().trim().to_owned();
        let key = form.key.read(cx).text().trim().to_owned();
        let name = form.name.read(cx).text().trim().to_owned();
        let reach = form.reach.unwrap_or(Reach::Cloud);
        let use_for: Vec<(Capability, String)> = form
            .use_for
            .iter()
            .filter(|e| e.2)
            .map(|e| (e.0, e.1.clone()))
            .collect();
        let taken: Vec<String> = self
            .ai
            .read
            .doc
            .provider
            .iter()
            .map(|p| p.id.clone())
            .collect();
        let id = slug(&name, &taken);
        self.ai.form.adding = true;
        self.ai.form.error = None;
        cx.notify();
        let window_id = format!("denial:app=org.denialwm.Settings;for={name}");
        let account = id.clone();
        let label = name.clone();
        let saving = cx.background_spawn(async move {
            if key.is_empty() {
                return Ok(None);
            }
            crate::keyring::save(&account, &label, &key, &window_id).map(Some)
        });
        cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let reference = match saved {
                    Ok(reference) => reference,
                    Err(error) => {
                        this.ai.form.adding = false;
                        this.ai.form.error = Some(format!("The key was not saved: {error}").into());
                        cx.notify();
                        return;
                    }
                };
                let provider = doc::Provider {
                    id: id.clone(),
                    name: Some(name.clone()),
                    kind: "openai-compatible".into(),
                    base_url: Some(address.clone()),
                    key: reference,
                    reach: Some(doc::reach_word(reach).into()),
                    ..doc::Provider::default()
                };
                this.ai_edit(cx, move |doc, registry| {
                    doc.add(provider, reach, &use_for, registry)
                });
                this.ai.form.adding = false;
                this.open(Self::parent(&this.screen), window, cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_come_from_names_and_stay_unique() {
        assert_eq!(slug("OpenAI (personal)", &[]), "openai-personal");
        assert_eq!(slug("aka", &["aka".into()]), "aka-2");
        assert_eq!(slug("Phone", &[]), "provider");
        assert_eq!(slug("!!", &[]), "provider");
    }

    #[test]
    fn the_assistant_is_ticked_first() {
        let models: Vec<String> = ["whisper-1", "gpt-5-mini", "gpt-4o-mini-transcribe"]
            .map(String::from)
            .into();
        let tasks = suggested(&models);
        assert_eq!(tasks[0], (Capability::Assistant, "gpt-5-mini".into()));
        assert_eq!(
            tasks[1],
            (Capability::Speech, "gpt-4o-mini-transcribe".into())
        );
    }
}
