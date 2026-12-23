//! One provider: what is live about it with Test, its connection (name,
//! address, key, where data goes), its place in each task (which opens the
//! task: a route has one home, its task's order), Skip on mobile data, and
//! Remove provider. The phone's own two show where they run and their
//! places only.

use std::rc::Rc;

use denial_ai_providers::{Reach, SecretRef};
use denial_look_gpui::Icon;
use gpui::{AnyElement, Context, Div, SharedString, prelude::*, px};

use super::super::state::Dialog;
use super::super::{Layer, Screen, Settings};
use super::AiScreen;
use super::list::{reach_glyph, task_glyph};
use crate::ai::probe::{self, Probe};
use crate::ai::view::{self, TASKS};

impl Settings {
    pub(super) fn provider_screen(
        &self,
        id: &SharedString,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let read = &self.ai.read;
        let live = layer.live();
        let Some(row) = read.providers.iter().find(|p| p.id == id.as_ref()) else {
            return vec![self.notice_row("Reading…")];
        };
        let mut parts = Vec::new();
        let file = read.provider(id);
        let base = file.and_then(|p| p.base_url.clone());
        let keyed = file.is_some_and(|p| p.key.is_some());
        let locked = keyed && read.keyring() != view::Keyring::Unlocked;
        if let Some(base) = base.clone() {
            let tested = self.ai.tests.get(id.as_ref());
            let (title, line, glyph) = match tested {
                _ if locked => (
                    "Keyring locked".to_owned(),
                    format!(
                        "{}\u{2019}s key cannot be read. An app that needs it asks for the keyring password; background jobs skip {}.",
                        row.name, row.name
                    ),
                    Icon::Lock,
                ),
                Some(None) => (
                    "Testing…".to_owned(),
                    probe::host(&base),
                    reach_glyph(row.reach),
                ),
                Some(Some(found)) => {
                    let (title, line, _) = found.words(keyed);
                    (title, line, reach_glyph(row.reach))
                }
                None => (
                    row.status.clone().unwrap_or_else(|| "Ready".into()),
                    format!("{} · {}", view::reach_short(row.reach), probe::host(&base)),
                    reach_glyph(row.reach),
                ),
            };
            let (label, unlock) = if locked {
                ("Unlock", true)
            } else {
                ("Test", false)
            };
            let test_id = id.clone();
            let button = self.small_button(
                "ai-test",
                label,
                live && tested != Some(&None),
                cx,
                move |this, _, cx| {
                    if unlock {
                        this.keyring_unlock(cx);
                    } else {
                        this.test_provider(test_id.clone(), cx);
                    }
                },
            );
            parts.push(
                self.group().child(
                    self.ai_row("ai-head", Some(glyph), title, None, Some(line))
                        .child(button),
                ),
            );
            let name = row.name.clone();
            let mut rows: Vec<AnyElement> = Vec::new();
            let rename_id = id.clone();
            let name_row = self
                .ai_row("ai-name", None, "Name", None, None)
                .child(self.value(name.clone()))
                .child(self.chevron());
            rows.push(
                self.live(name_row, live, cx, move |this, _, cx| {
                    this.ask_rename(rename_id.clone(), name.clone(), cx)
                })
                .into_any_element(),
            );
            rows.push(
                self.ai_row("ai-address", None, "Address", None, None)
                    .child(self.value(base.clone()))
                    .into_any_element(),
            );
            let key_line = match (keyed, read.ending(id)) {
                (true, Some(end)) => format!("Saved in your keyring, ends {end}"),
                (true, None) if locked => "Saved in your keyring".to_owned(),
                (true, None) => "Not found in your keyring".to_owned(),
                (false, _) => "None: a server of your own needs none".to_owned(),
            };
            rows.push(
                self.ai_row("ai-key", None, "Key", Some(key_line), None)
                    .into_any_element(),
            );
            let minimum = probe::reach(&base).unwrap_or(Reach::Cloud);
            let on_tailnet = if minimum == Reach::Devices {
                "The address is on your Tailscale network"
            } else {
                "Not on your Tailscale network"
            };
            let reach_row = self
                .ai_row(
                    "ai-reach",
                    None,
                    "Where data goes",
                    Some(on_tailnet.into()),
                    None,
                )
                .child(self.value(view::reach_name(row.reach)))
                .when(minimum == Reach::Devices, |row| row.child(self.chevron()));
            let reach_id = id.clone();
            let current = row.reach;
            rows.push(
                self.live(
                    reach_row,
                    live && minimum == Reach::Devices,
                    cx,
                    move |this, _, cx| this.ask_reach(reach_id.clone(), current, cx),
                )
                .into_any_element(),
            );
            parts.push(self.named(Some("Connection".into()), false, self.stack(rows)));
        } else {
            parts.push(self.group().child(self.ai_row(
                "ai-head",
                Some(Icon::Device),
                view::reach_short(Reach::Phone),
                Some("Built in; cannot be removed".into()),
                None,
            )));
        }
        if let Some(registry) = &read.registry {
            let rows = view::places(registry, id)
                .into_iter()
                .map(|(task, models, place)| {
                    let index = TASKS.iter().position(|t| *t == task).unwrap_or(0);
                    let row = self
                        .ai_row(
                            ("ai-place", index),
                            Some(task_glyph(task)),
                            view::task_name(task),
                            Some(models),
                            None,
                        )
                        .child(self.value(place))
                        .child(self.chevron());
                    self.live(row, live, cx, move |this, window, cx| {
                        this.open(Screen::Ai(AiScreen::Task(index)), window, cx)
                    })
                    .into_any_element()
                });
            let rows: Vec<AnyElement> = rows.collect();
            if !rows.is_empty() {
                parts.push(self.named(Some("Place in each task".into()), false, self.stack(rows)));
            }
        }
        if let Some(file) = file.filter(|p| p.kind != "on-device") {
            let skip = file.skip_on_metered.unwrap_or(row.reach == Reach::Cloud);
            let line = if row.reach == Reach::Devices {
                format!("Tailscale reaches {} over mobile data too", row.name)
            } else {
                "Mobile data can cost; the next route answers instead".to_owned()
            };
            let toggle_id = id.clone();
            let toggle = self
                .ai_row("ai-metered", None, "Skip on mobile data", Some(line), None)
                .child(self.toggle(skip));
            let toggle = self.live(toggle, live, cx, move |this, _, cx| {
                let id = toggle_id.to_string();
                this.ai_edit(cx, move |doc, _| {
                    if let Some(p) = doc.provider_mut(&id) {
                        p.skip_on_metered = Some(!skip);
                    }
                })
            });
            parts.push(self.named(
                Some("When to skip".into()),
                false,
                self.group().child(toggle),
            ));
            let remove_id = id.clone();
            let remove = self.ai_row("ai-remove", None, "Remove provider", None, None);
            let remove = self.live(remove, live, cx, move |this, _, cx| {
                this.ask_remove(remove_id.clone(), cx)
            });
            parts.push(self.group().mt(px(self.gap())).child(remove));
        }
        parts
    }

    /// Test: asks the provider's address for its models, with its saved
    /// key, read only when the keyring is unlocked (no prompt).
    fn test_provider(&mut self, id: SharedString, cx: &mut Context<Self>) {
        let Some(file) = self.ai.read.provider(&id).cloned() else {
            return;
        };
        let Some(base) = file.base_url.clone() else {
            return;
        };
        self.ai.tests.insert(id.to_string(), None);
        cx.notify();
        let key = file
            .key
            .as_deref()
            .and_then(|k| k.strip_prefix("secret-service:"))
            .and_then(|k| k.split_once('/'))
            .map(|(service, account)| SecretRef {
                service: service.into(),
                account: account.into(),
            });
        let testing = cx.background_spawn(async move {
            let secret = key.and_then(|key| {
                denial_ai_providers::secrets::SecretService
                    .resolve(&key, None)
                    .ok()
            });
            probe::run(&base, secret.as_deref())
        });
        cx.spawn(async move |this, cx| {
            let found: Probe = testing.await;
            let _ = this.update(cx, |this, cx| {
                this.ai.tests.insert(id.to_string(), Some(found));
                cx.notify();
            });
        })
        .detach();
    }

    fn ask_rename(&mut self, id: SharedString, name: String, cx: &mut Context<Self>) {
        self.output_field
            .update(cx, |field, cx| field.set_text(name, cx));
        self.show(
            Dialog::TextEdit {
                title: "Name".into(),
                detail: "Shown in every list",
                valid: Rc::new(|text: &str| {
                    !text.trim().is_empty() && !text.contains([';', '\n', '\r'])
                }),
                save: Rc::new(move |this, text, cx| {
                    let id = id.to_string();
                    this.ai_edit(cx, move |doc, _| {
                        if let Some(p) = doc.provider_mut(&id) {
                            p.name = Some(text.trim().to_owned());
                        }
                    })
                }),
            },
            cx,
        );
    }

    /// Where data goes, for an address on the tailnet: Your devices or
    /// Cloud. Never below what the address allows.
    fn ask_reach(&mut self, id: SharedString, current: Reach, cx: &mut Context<Self>) {
        self.show(
            Dialog::Pick {
                title: "Where data goes".into(),
                options: vec!["Your devices".into(), "Cloud".into()],
                picked: usize::from(current == Reach::Cloud),
                pick: Rc::new(move |this, picked, window, cx| {
                    let id = id.to_string();
                    let reach = if picked == 1 { "cloud" } else { "devices" };
                    this.dismiss(window, cx);
                    this.ai_edit(cx, move |doc, _| {
                        if let Some(p) = doc.provider_mut(&id) {
                            p.reach = Some(reach.into());
                        }
                    })
                }),
            },
            cx,
        );
    }

    fn ask_remove(&mut self, id: SharedString, cx: &mut Context<Self>) {
        let name = self.ai_title(&AiScreen::Provider(id.clone()));
        self.show(
            Dialog::Confirm {
                title: format!("Remove {name}?").into(),
                consequence: "Its routes leave every task, and its key leaves your keyring.".into(),
                action: "Remove",
                confirm: Rc::new(move |this, window, cx| {
                    let account = id.to_string();
                    let gone = account.clone();
                    this.ai_edit(cx, move |doc, _| doc.remove(&gone));
                    cx.background_spawn(async move {
                        let _ = crate::keyring::remove(&account);
                    })
                    .detach();
                    this.open(Self::parent(&this.screen), window, cx);
                }),
            },
            cx,
        );
    }
}
