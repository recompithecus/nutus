//! What the AI providers screens show, worked out once from the registry,
//! the runtime history and health, and the keyring's state, so render only
//! reads it. Words follow the approved mock (CONCEPT.md, data.js): a state
//! is said in words, never a coloured dot.

use denial_ai_providers::{
    Capability, Context, Endpoint, Failure, Fit, Health, History, Reach, Registry, Route, Runtime,
    Service, Skip,
};

/// The tasks in the order the page lists them.
pub const TASKS: [Capability; 8] = [
    Capability::Speech,
    Capability::Ocr,
    Capability::PrivateDetails,
    Capability::Assistant,
    Capability::PhotoSearch,
    Capability::Translation,
    Capability::NoiseRemoval,
    Capability::ScanCleanup,
];

pub fn task_name(task: Capability) -> &'static str {
    match task {
        Capability::Speech => "Speech to text",
        Capability::Ocr => "Text in images",
        Capability::PrivateDetails => "Private details",
        Capability::Assistant => "Assistant",
        Capability::PhotoSearch => "Photo search",
        Capability::Translation => "Translation",
        Capability::NoiseRemoval => "Noise removal",
        Capability::ScanCleanup => "Scan cleanup",
    }
}

/// Who asks for a task, under the page's name.
pub fn used_by(task: Capability) -> &'static str {
    match task {
        Capability::Speech => "Used by Dictation, Captions and Voice notes.",
        Capability::Ocr => "Used by Markup, Scan cleanup and Photo search.",
        Capability::PrivateDetails => "Used by Markup, to find what to hide.",
        Capability::Assistant => "Used by the assistant.",
        Capability::PhotoSearch => "Used by Photos.",
        Capability::Translation => "Used by Translate and Captions.",
        Capability::NoiseRemoval => "Used by the microphone filter.",
        Capability::ScanCleanup => "Used by the document scanner.",
    }
}

pub fn service_name(service: Service) -> &'static str {
    match service {
        Service::Speech => "Dictation",
        Service::Markup => "Markup",
        Service::Photos => "Photos",
        Service::Scanner => "Scan cleanup",
        Service::Assistant => "Assistant",
        Service::Translate => "Translation",
        Service::Captions => "Captions",
        Service::VoiceNotes => "Voice notes",
        Service::Microphone => "Microphone filter",
        Service::Settings => "Settings",
    }
}

/// A reach as a limit's option.
pub fn reach_name(reach: Reach) -> &'static str {
    match reach {
        Reach::Phone => "This phone",
        Reach::Devices => "Your devices",
        Reach::Cloud => "Cloud",
    }
}

/// A reach as a provider's line says it.
pub fn reach_short(reach: Reach) -> &'static str {
    match reach {
        Reach::Phone => "On this phone",
        Reach::Devices => "Your devices",
        Reach::Cloud => "Cloud service",
    }
}

pub fn context_name(context: Context) -> &'static str {
    match context {
        Context::PasswordField => "Dictation into password fields",
        Context::MarkupRedact => "Markup redact",
    }
}

/// The contexts of a task, each with its own limit.
pub fn contexts(task: Capability) -> &'static [Context] {
    match task {
        Capability::Speech => &[Context::PasswordField],
        Capability::Ocr => &[Context::MarkupRedact],
        _ => &[],
    }
}

/// Whether a route can run here, from what the phone knows without
/// asking a service. Only facts checked on asama are said: the NPU has no
/// live speech model (verified 2026-12-21), and noise removal cannot run
/// remotely.
pub fn fit(task: Capability, route: &Route) -> Result<(), (Fit, &'static str)> {
    match (&route.endpoint, task) {
        (Endpoint::Local(Runtime::Npu), Capability::Speech) => {
            Err((Fit::Unsupported, "No NPU model for live speech yet"))
        }
        (Endpoint::Remote { .. }, Capability::NoiseRemoval) => {
            Err((Fit::Unsupported, "Only this phone can do this"))
        }
        _ => Ok(()),
    }
}

/// The keyring, as the routes need it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keyring {
    Unlocked,
    Locked,
    Missing,
}

/// One provider in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct ProviderRow {
    pub id: String,
    pub name: String,
    pub reach: Reach,
    /// "Your devices, 4 tasks", or the reach alone above a status.
    pub line: String,
    /// Something live, one ink step up: "Unreachable since 10:41".
    pub status: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskRow {
    pub task: Capability,
    pub name: &'static str,
    /// "aka, then This phone (CPU)".
    pub summary: String,
}

/// What a route's row offers at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Unlock,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RouteRow {
    pub provider: String,
    pub model: String,
    pub name: String,
    pub reach: Reach,
    /// The model, unless the reason says it all.
    pub model_line: Option<String>,
    pub status: Option<String>,
    /// Skipped without trying: drawn faint, in place.
    pub faint: bool,
    pub action: Option<Action>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecentRow {
    pub title: String,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextRow {
    pub context: Context,
    pub name: &'static str,
    pub value: Reach,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskPage {
    pub task: Capability,
    pub rows: Vec<RouteRow>,
    pub limit: Reach,
    pub contexts: Vec<ContextRow>,
    pub recent: Vec<RecentRow>,
    /// Noise removal: no order, one line why.
    pub only_here: bool,
}

/// What the screens need besides the registry, read by the caller.
pub struct Live<'a> {
    pub health: &'a dyn Fn(&str) -> Option<Health>,
    pub history: &'a dyn Fn(Capability) -> History,
    pub keyring: Keyring,
    /// A Unix time as the clock shows it: "10:42".
    pub time: &'a dyn Fn(u64) -> String,
}

/// A provider's live state in words.
pub fn status(health: &Health, time: &dyn Fn(u64) -> String) -> String {
    match health.failure {
        _ if health.cooling() && !matches!(health.failure, Failure::Unreachable) => {
            format!(
                "Cooling down, retry {}",
                (time)(health.retry_at.unwrap_or(health.at))
            )
        }
        Failure::Unreachable => format!("Unreachable since {}", (time)(health.at)),
        Failure::Timeout => format!("No answer in time, {}", (time)(health.at)),
        Failure::KeyRefused => "Key refused".into(),
        Failure::RateLimited { retry_at } => format!("Rate limited until {}", (time)(retry_at)),
        Failure::Server | Failure::Engine => format!("Failed at {}", (time)(health.at)),
        Failure::KeyringLocked => "Keyring locked".into(),
    }
}

fn keyed(route: &Route) -> bool {
    matches!(&route.endpoint, Endpoint::Remote { key: Some(_), .. })
}

/// Every provider: the phone's two first, then the file's, in its order.
pub fn providers(
    registry: &Registry,
    names: &[(String, String, Reach, bool)],
    live: &Live,
) -> Vec<ProviderRow> {
    let used = |id: &str| {
        TASKS
            .iter()
            .filter(|t| registry.order(**t).iter().any(|r| r.provider == id))
            .count()
    };
    let mut rows = vec![
        (
            "phone-npu".to_owned(),
            "This phone (NPU)".to_owned(),
            Reach::Phone,
            false,
        ),
        (
            "phone-cpu".to_owned(),
            "This phone (CPU)".to_owned(),
            Reach::Phone,
            false,
        ),
    ];
    rows.extend(
        names
            .iter()
            .filter(|(id, ..)| !id.starts_with("phone-"))
            .cloned(),
    );
    rows.into_iter()
        .map(|(id, name, reach, has_key)| {
            let status = if has_key && live.keyring == Keyring::Locked {
                Some("Keyring locked".to_owned())
            } else {
                (live.health)(&id).map(|h| status(&h, live.time))
            };
            let count = used(&id);
            let line = match &status {
                Some(_) => reach_short(reach).to_owned(),
                None => format!(
                    "{}, {count} {}",
                    reach_short(reach),
                    if count == 1 { "task" } else { "tasks" }
                ),
            };
            ProviderRow {
                id,
                name,
                reach,
                line,
                status,
            }
        })
        .collect()
}

/// Whether a route is skipped without trying, and why.
fn skipped(
    task: Capability,
    route: &Route,
    limit: Reach,
    keyring: Keyring,
) -> Option<(String, Option<Action>)> {
    if route.reach > limit {
        let stays = match limit {
            Reach::Phone => "this phone",
            Reach::Devices => "your devices",
            Reach::Cloud => "the cloud",
        };
        return Some((format!("Not allowed: this task stays on {stays}"), None));
    }
    if let Err((_, why)) = fit(task, route) {
        return Some((why.to_owned(), None));
    }
    if keyed(route) && keyring != Keyring::Unlocked {
        let why = if task == Capability::PhotoSearch {
            "Keyring locked: skipped. Indexing never asks"
        } else {
            "Keyring locked: skipped"
        };
        return Some((why.to_owned(), Some(Action::Unlock)));
    }
    None
}

/// Each task with who serves it first.
pub fn tasks(registry: &Registry, keyring: Keyring) -> Vec<TaskRow> {
    TASKS
        .iter()
        .map(|&task| {
            let limit = registry.limit(task, None).unwrap_or(Reach::Phone);
            let ready: Vec<&str> = registry
                .order(task)
                .iter()
                .filter(|r| skipped(task, r, limit, keyring).is_none())
                .map(|r| r.name.as_str())
                .collect();
            let summary = match ready.as_slice() {
                [] => "Nothing can run".to_owned(),
                [one] if task == Capability::NoiseRemoval => format!("{} only", phone_name(one)),
                [one] => format!("{} only", phone_name(one)),
                [first, second, ..] => {
                    format!("{}, then {}", phone_name(first), phone_name(second))
                }
            };
            TaskRow {
                task,
                name: task_name(task),
                summary,
            }
        })
        .collect()
}

/// The built-in providers' names as the page says them.
fn phone_name(id_or_name: &str) -> String {
    match id_or_name {
        "phone-npu" => "This phone (NPU)".into(),
        "phone-cpu" => "This phone (CPU)".into(),
        other => other.into(),
    }
}

/// One task's page.
pub fn task_page(registry: &Registry, task: Capability, live: &Live) -> TaskPage {
    let limit = registry.limit(task, None).unwrap_or(Reach::Phone);
    let history = (live.history)(task);
    let last = history.last_used.as_ref();
    let rows = registry
        .order(task)
        .iter()
        .map(|route| {
            let name = phone_name(&route.name);
            let skip = skipped(task, route, limit, live.keyring);
            let answered = last
                .filter(|record| record.served.as_deref() == Some(route.id().as_str()))
                .map(|record| format!("Answered the last request, {}", (live.time)(record.at)));
            let health = (live.health)(&route.provider).map(|h| status(&h, live.time));
            let (status, faint, action) = match skip {
                Some((why, action)) => (Some(why), true, action),
                None => (health.or(answered), false, None),
            };
            let says_all = fit(task, route).is_err() && route.reach <= limit;
            RouteRow {
                provider: route.provider.clone(),
                model: route.model.clone(),
                name,
                reach: route.reach,
                model_line: (!says_all).then(|| route.model.clone()),
                status,
                faint,
                action,
            }
        })
        .collect();
    let contexts = contexts(task)
        .iter()
        .map(|&context| {
            let value = registry.limit(task, Some(context)).unwrap_or(Reach::Phone);
            let line = match (context, value) {
                (_, Reach::Phone) => "This phone by default; you can widen it".to_owned(),
                (Context::PasswordField, reach) => {
                    format!("Passwords you dictate go to {}", lower(reach))
                }
                (Context::MarkupRedact, reach) => {
                    format!("Screenshots Markup checks go to {}", lower(reach))
                }
            };
            ContextRow {
                context,
                name: context_name(context),
                value,
                line,
            }
        })
        .collect();
    let recent = history
        .recent
        .iter()
        .map(|record| recent_row(registry, task, record, live.time))
        .collect();
    TaskPage {
        task,
        rows,
        limit,
        contexts,
        recent,
        only_here: task == Capability::NoiseRemoval,
    }
}

fn lower(reach: Reach) -> &'static str {
    match reach {
        Reach::Phone => "this phone",
        Reach::Devices => "your devices",
        Reach::Cloud => "the cloud",
    }
}

fn route_name(registry: &Registry, task: Capability, id: &str) -> String {
    registry
        .order(task)
        .iter()
        .find(|r| r.id() == id)
        .map_or_else(
            || id.split('/').next().unwrap_or(id).to_owned(),
            |r| phone_name(&r.name),
        )
}

/// "Dictation, 10:42" over "This phone (CPU). aka did not answer in time".
pub fn recent_row(
    registry: &Registry,
    task: Capability,
    record: &denial_ai_providers::Record,
    time: &dyn Fn(u64) -> String,
) -> RecentRow {
    let title = format!("{}, {}", service_name(record.service), (time)(record.at));
    let why = record.skipped.first().map(|(id, skip)| {
        let name = route_name(registry, task, id);
        match skip {
            Skip::Failed(Failure::Timeout) => format!("{name} did not answer in time"),
            Skip::Failed(Failure::Unreachable) | Skip::CoolingDown => {
                format!("{name} was unreachable")
            }
            Skip::Failed(Failure::KeyRefused) => format!("{name} refused the key"),
            Skip::Failed(Failure::RateLimited { .. }) => format!("{name} was rate limited"),
            Skip::KeyringLocked | Skip::Failed(Failure::KeyringLocked) => {
                "Keyring locked".to_owned()
            }
            Skip::Failed(_) => format!("{name} failed"),
            Skip::NotAllowed => format!("{name} is not allowed"),
            Skip::CantRun(_) => format!("{name} cannot run here"),
            Skip::Offline => "Offline".to_owned(),
            Skip::Metered => format!("{name} skipped on mobile data"),
        }
    });
    let line = match (&record.served, why) {
        (Some(id), Some(why)) => format!("{}. {why}", route_name(registry, task, id)),
        (Some(id), None) => format!(
            "{}. {}",
            route_name(registry, task, id),
            seconds(record.elapsed_ms)
        ),
        (None, Some(why)) => format!("Nothing answered. {why}"),
        (None, None) => "Nothing answered".to_owned(),
    };
    RecentRow { title, line }
}

fn seconds(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

/// A provider's place in each task that offers it: "1st of 5", or "Not
/// used".
pub fn places(registry: &Registry, id: &str) -> Vec<(Capability, String, String)> {
    TASKS
        .iter()
        .filter_map(|&task| {
            let order = registry.order(task);
            let models: Vec<&str> = order
                .iter()
                .filter(|r| r.provider == id)
                .map(|r| r.model.as_str())
                .collect();
            let place = order.iter().position(|r| r.provider == id)?;
            Some((
                task,
                models.join(", "),
                format!("{} of {}", ordinal(place + 1), order.len()),
            ))
        })
        .collect()
}

pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
