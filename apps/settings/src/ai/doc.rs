//! The providers file as Settings edits it,
//! `$XDG_CONFIG_HOME/denial/ai-providers.toml`. Phonewave's
//! `denial-ai-providers` reads the file and decides every route; it has no
//! writer, so Settings keeps this mirror of its fields to change them, and
//! saves nothing the crate would refuse: every save is parsed by the crate
//! first. Keys are never in the file, only `secret-service:` references.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use denial_ai_providers::{Capability, Context, Reach, Registry};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provider: Vec<Provider>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub capability: BTreeMap<String, Task>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_on_metered: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub offers: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Task {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contexts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routes: Option<Vec<Entry>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

/// The file's name in the words of the crate's error, which hides its text.
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the providers file is not valid",
    )
}

/// The file's path, as the crate finds it.
pub fn path() -> Option<PathBuf> {
    let var = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))?;
    Some(base.join("denial/ai-providers.toml"))
}

/// The runtime folder the crate keeps its history in.
pub fn runtime() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// A reach in the file's words.
pub fn reach_word(reach: Reach) -> &'static str {
    match reach {
        Reach::Phone => "phone",
        Reach::Devices => "devices",
        Reach::Cloud => "cloud",
    }
}

/// A task's or context's name in the file.
pub fn task_word(task: Capability) -> &'static str {
    match task {
        Capability::Speech => "speech",
        Capability::Ocr => "ocr",
        Capability::PrivateDetails => "private-details",
        Capability::Assistant => "assistant",
        Capability::PhotoSearch => "photo-search",
        Capability::Translation => "translation",
        Capability::NoiseRemoval => "noise-removal",
        Capability::ScanCleanup => "scan-cleanup",
    }
}

pub fn context_word(context: Context) -> &'static str {
    match context {
        Context::PasswordField => "password-field",
        Context::MarkupRedact => "markup-redact",
    }
}

impl Doc {
    /// The file as it is; an empty one when there is none.
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|_| invalid()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self {
                version: 1,
                ..Self::default()
            }),
            Err(e) => Err(e),
        }
    }

    pub fn text(&self) -> io::Result<String> {
        toml::to_string(self).map_err(|_| invalid())
    }

    /// The registry this document makes, as every service will read it.
    pub fn registry(&self, runtime: PathBuf) -> io::Result<Registry> {
        Registry::parse(&self.text()?, runtime)
    }

    /// Writes the file, readable by the user alone, through a temporary
    /// file renamed over it; only a document the crate accepts.
    pub fn save(&self, path: &Path, runtime: PathBuf) -> io::Result<()> {
        let text = self.text()?;
        Registry::parse(&text, runtime)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let pending = path.with_extension("toml.pending");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&pending)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(pending, path)
    }

    fn task(&mut self, task: Capability) -> &mut Task {
        self.capability
            .entry(task_word(task).to_owned())
            .or_default()
    }

    /// A task's order, as the person dragged it. `order` is the registry's
    /// order rearranged: (provider, model) pairs; timeouts stay with their
    /// route.
    pub fn set_order(&mut self, task: Capability, order: &[(String, String)], registry: &Registry) {
        let timeouts: BTreeMap<(String, String), Option<u64>> = registry
            .order(task)
            .iter()
            .map(|r| ((r.provider.clone(), r.model.clone()), self.timeout(task, r)))
            .collect();
        let routes = order
            .iter()
            .map(|(provider, model)| Entry {
                provider: provider.clone(),
                model: model.clone(),
                timeout_ms: timeouts
                    .get(&(provider.clone(), model.clone()))
                    .copied()
                    .flatten(),
            })
            .collect();
        self.task(task).routes = Some(routes);
    }

    /// The timeout the file gives a route, not the crate's default.
    fn timeout(&self, task: Capability, route: &denial_ai_providers::Route) -> Option<u64> {
        self.capability
            .get(task_word(task))
            .and_then(|t| t.routes.as_ref())
            .and_then(|routes| {
                routes
                    .iter()
                    .find(|e| e.provider == route.provider && e.model == route.model)
            })
            .and_then(|e| e.timeout_ms)
    }

    /// Back to the suggested order, worked out from the providers' offers.
    pub fn reset_order(&mut self, task: Capability) {
        self.task(task).routes = None;
    }

    pub fn set_ceiling(&mut self, task: Capability, reach: Reach) {
        self.task(task).ceiling = Some(reach_word(reach).to_owned());
    }

    /// A context's limit; This phone is the default, and leaves no line.
    pub fn set_context(&mut self, task: Capability, context: Context, reach: Reach) {
        let contexts = &mut self.task(task).contexts;
        if reach == Reach::Phone {
            contexts.remove(context_word(context));
        } else {
            contexts.insert(
                context_word(context).to_owned(),
                reach_word(reach).to_owned(),
            );
        }
    }

    pub fn provider_mut(&mut self, id: &str) -> Option<&mut Provider> {
        self.provider.iter_mut().find(|p| p.id == id)
    }

    /// Adds a remote provider and puts it at the end of each task in
    /// `use_for`, with its model; raises the task's limit to the provider's
    /// reach where it was lower ("Assistant will be allowed to use the
    /// cloud"). The task's present order is written out first, so adding a
    /// provider never reorders what was there.
    pub fn add(
        &mut self,
        provider: Provider,
        reach: Reach,
        use_for: &[(Capability, String)],
        registry: &Registry,
    ) {
        let id = provider.id.clone();
        self.provider.push(provider);
        for (task, model) in use_for {
            let mut order: Vec<(String, String)> = registry
                .order(*task)
                .iter()
                .map(|r| (r.provider.clone(), r.model.clone()))
                .collect();
            order.push((id.clone(), model.clone()));
            self.set_order(*task, &order, registry);
            let limit = registry.limit(*task, None).unwrap_or(Reach::Phone);
            if limit < reach {
                self.set_ceiling(*task, reach);
            }
        }
    }

    /// Removes a provider and its routes. Built-in providers stay.
    pub fn remove(&mut self, id: &str) {
        if matches!(id, "phone-cpu" | "phone-npu") {
            return;
        }
        // A suggested order follows the offers, which go with the provider.
        for routes in self
            .capability
            .values_mut()
            .filter_map(|t| t.routes.as_mut())
        {
            routes.retain(|e| e.provider != id);
        }
        self.provider.retain(|p| p.id != id);
    }
}

#[cfg(test)]
#[path = "doc_tests.rs"]
pub(crate) mod tests;
