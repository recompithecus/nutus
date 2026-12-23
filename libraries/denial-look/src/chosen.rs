//! The theme the settings name, as it is now: its values, and what its
//! package brings.

use std::sync::{Mutex, MutexGuard, Once, PoisonError};

use crate::files::settings;
use crate::fonts::{self, ThemeFont};
use crate::installed;
use crate::theme::{self, DENIAL, Surfaces, Theme};

/// A chosen theme. Two are equal when an app looks the same with both.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chosen {
    pub theme: &'static Theme,
    pub fonts: Vec<ThemeFont>,
    /// What it makes surfaces of, if it says.
    pub surfaces: Option<Surfaces>,
    /// The accent it suggests, 0xRRGGBB.
    pub accent: Option<u32>,
}

impl Chosen {
    /// What `id` names; Denial's own when there is none, or when no theme has
    /// that id, which is said once.
    pub fn of(id: Option<&str>) -> Self {
        static UNKNOWN: Once = Once::new();
        let own = Self {
            theme: &DENIAL,
            fonts: Vec::new(),
            surfaces: None,
            accent: None,
        };
        let Some(id) = id.filter(|id| *id != DENIAL.id) else {
            return own;
        };
        let found = installed::by_id(id);
        // What a theme says for both, the apps take of one for the shell only.
        let surfaces = found.as_ref().and_then(|found| found.surfaces);
        let accent = found.as_ref().and_then(|found| found.accent);
        if let Some(theme) = found.as_ref().and_then(|found| found.theme) {
            let package = found.and_then(|found| found.place.package);
            return Self {
                theme,
                fonts: fonts::of(package.as_deref()),
                surfaces,
                accent,
            };
        }
        let compiled = theme::contributed().find(|theme| theme.id == id);
        if compiled.is_none() && found.is_none() {
            UNKNOWN.call_once(|| log::warn!("no theme {id:?}; Denial's own look instead"));
        }
        Self {
            theme: compiled.unwrap_or(&DENIAL),
            surfaces,
            accent,
            ..own
        }
    }

    /// The id the settings name a theme by, if any, and what it is now.
    pub fn now() -> (Option<String>, Self) {
        let id = settings()["appearance"]["theme"]
            .as_str()
            .map(str::to_owned);
        let chosen = Self::of(id.as_deref());
        (id, chosen)
    }
}

/// What [`crate::Look::load`] last took, which a watch made next starts from.
pub(crate) fn last_loaded() -> MutexGuard<'static, Option<Chosen>> {
    static LOADED: Mutex<Option<Chosen>> = Mutex::new(None);
    LOADED.lock().unwrap_or_else(PoisonError::into_inner)
}
