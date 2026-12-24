//! What the AI screens show, read off the main thread and kept here: the
//! providers file, the registry the crate makes of it, every provider's
//! health and every task's history from the runtime folder, and the
//! keyring. Read again when a screen shows and the last read is older than
//! `STALE`; render only reads what is here. An edit changes a copy of the
//! file, saves it off the main thread (the crate checks it first) and
//! reads everything again.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use denial_ai_providers::{Capability, Reach, Registry};
use denial_look_gpui::input::TextInput;
use gpui::{Context, Entity, SharedString, prelude::*};

use super::super::Settings;
use crate::ai::doc::{self, Doc};
use crate::ai::probe::Probe;
use crate::ai::view::{self, Keyring, Live, ProviderRow, TaskPage, TaskRow};
use crate::keyring::{self, Saved, State};

/// The screens read again after this long while they show.
const STALE: Duration = Duration::from_secs(2);

/// Everything one read found.
#[derive(Default)]
pub(super) struct Read {
    pub doc: Doc,
    pub registry: Option<Registry>,
    pub error: Option<String>,
    pub providers: Vec<ProviderRow>,
    pub tasks: Vec<TaskRow>,
    pub pages: BTreeMap<Capability, TaskPage>,
    pub keyring: Option<State>,
    pub saved: Vec<Saved>,
}

impl Read {
    pub(super) fn keyring(&self) -> Keyring {
        match self.keyring {
            Some(State::Unlocked) => Keyring::Unlocked,
            Some(State::Locked) => Keyring::Locked,
            _ => Keyring::Missing,
        }
    }

    /// The key a provider has saved: its last four, from the attribute.
    pub(super) fn ending(&self, id: &str) -> Option<&str> {
        self.saved
            .iter()
            .find(|saved| saved.account == id)
            .map(|saved| saved.last4.as_str())
    }

    pub(super) fn provider(&self, id: &str) -> Option<&doc::Provider> {
        self.doc.provider.iter().find(|p| p.id == id)
    }
}

/// Add provider's form.
pub(super) struct Form {
    pub address: Entity<TextInput>,
    pub key: Entity<TextInput>,
    pub name: Entity<TextInput>,
    pub testing: bool,
    pub probe: Option<Probe>,
    /// The tasks ticked under "Use it for", each with its model.
    pub use_for: Vec<(Capability, String, bool)>,
    pub reach: Option<Reach>,
    pub adding: bool,
    pub error: Option<SharedString>,
}

pub(crate) struct Ai {
    pub(super) read: Read,
    pub(super) read_at: Cell<Option<Instant>>,
    pub(super) form: Form,
    pub(super) drag: Option<super::drag::Drag>,
    /// A provider's Test: running, or what it found, by provider id.
    pub(super) tests: HashMap<String, Option<Probe>>,
}

impl Ai {
    pub(crate) fn new(look: &denial_look::Look, cx: &mut Context<Settings>) -> Self {
        let field = |hint: &str, secret: bool, cx: &mut Context<Settings>| {
            let hint = hint.to_owned();
            cx.new(|cx| {
                let mut field = TextInput::new(hint, look, 1, cx);
                field.set_secret(secret, cx);
                field
            })
        };
        let form = Form {
            address: field("http://desk:8000/v1", false, cx),
            key: field("Optional for a server of your own", true, cx),
            name: field("Shown in every list", false, cx),
            testing: false,
            probe: None,
            use_for: Vec::new(),
            reach: None,
            adding: false,
            error: None,
        };
        Self {
            read: Read::default(),
            read_at: Cell::new(None),
            form,
            drag: None,
            tests: HashMap::new(),
        }
    }
}

/// A Unix time as the clock shows it.
pub(super) fn clock(at: u64, twenty_four: bool) -> String {
    crate::clock::time_text(&crate::clock::local(at as libc::time_t), twenty_four)
}

/// Reads everything, off the main thread.
pub(super) fn read(twenty_four: bool) -> Read {
    let keyring_state = keyring::state();
    let saved = keyring::saved().unwrap_or_default();
    let (Some(path), Some(runtime)) = (doc::path(), doc::runtime()) else {
        return Read {
            error: Some("No configuration or runtime folder".into()),
            keyring: Some(keyring_state),
            saved,
            ..Read::default()
        };
    };
    let doc = match Doc::load(&path) {
        Ok(doc) => doc,
        Err(error) => {
            return Read {
                error: Some(error.to_string()),
                keyring: Some(keyring_state),
                saved,
                ..Read::default()
            };
        }
    };
    let registry = match doc.registry(runtime) {
        Ok(registry) => registry,
        Err(error) => {
            return Read {
                doc,
                error: Some(error.to_string()),
                keyring: Some(keyring_state),
                saved,
                ..Read::default()
            };
        }
    };
    let keyring = match keyring_state {
        State::Unlocked => Keyring::Unlocked,
        State::Locked => Keyring::Locked,
        _ => Keyring::Missing,
    };
    let health = |id: &str| registry.health(id).ok().flatten();
    let history = |task| registry.history(task).unwrap_or_default();
    let time = move |at: u64| clock(at, twenty_four);
    let live = Live {
        health: &health,
        history: &history,
        keyring,
        time: &time,
    };
    let names: Vec<(String, String, Reach, bool)> = doc
        .provider
        .iter()
        .filter(|p| p.kind != "on-device")
        .map(|p| {
            let reach = view::TASKS
                .iter()
                .flat_map(|t| registry.order(*t))
                .find(|r| r.provider == p.id)
                .map(|r| r.reach)
                .or_else(|| p.base_url.as_deref().and_then(crate::ai::probe::reach))
                .unwrap_or(Reach::Cloud);
            (
                p.id.clone(),
                p.name.clone().unwrap_or_else(|| p.id.clone()),
                reach,
                p.key.is_some(),
            )
        })
        .collect();
    let providers = view::providers(&registry, &names, &live);
    let tasks = view::tasks(&registry, keyring);
    let pages = view::TASKS
        .iter()
        .map(|&task| (task, view::task_page(&registry, task, &live)))
        .collect();
    Read {
        doc,
        registry: Some(registry),
        error: None,
        providers,
        tasks,
        pages,
        keyring: Some(keyring_state),
        saved,
    }
}

impl Settings {
    fn twenty_four(&self) -> bool {
        crate::catalog::find("time.24").is_some_and(|item| self.on(item))
    }

    /// Reads again when the last read is stale; `force` reads now.
    pub(in crate::settings) fn ai_refresh(&self, force: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let at = self.ai.read_at.get();
        if !force && at.is_some_and(|at| now.duration_since(at) < STALE) {
            return;
        }
        self.ai.read_at.set(Some(now));
        let twenty_four = self.twenty_four();
        let reading = cx.background_spawn(async move { read(twenty_four) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.ai.read = read;
                cx.notify();
            });
        })
        .detach();
    }

    /// Changes the providers file with `change` and saves it off the main
    /// thread; a file the crate refuses is not saved and the page says why.
    pub(super) fn ai_edit(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Doc, &Registry) + Send + 'static,
    ) {
        let Some(registry_text) = self.ai.read.doc.text().ok() else {
            return;
        };
        let mut doc = self.ai.read.doc.clone();
        let saving = cx.background_spawn(async move {
            let (Some(path), Some(runtime)) = (doc::path(), doc::runtime()) else {
                return Err("No configuration folder".to_owned());
            };
            let registry =
                Registry::parse(&registry_text, runtime.clone()).map_err(|e| e.to_string())?;
            change(&mut doc, &registry);
            doc.save(&path, runtime).map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = saving.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.ai.read.error = Some(error);
                }
                this.ai_refresh(true, cx);
            });
        })
        .detach();
    }
}
