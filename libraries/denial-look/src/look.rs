//! The look an app takes from Denial's settings.

use std::sync::{Mutex, MutexGuard, PoisonError};


use crate::Look;
use crate::accent;
use crate::settings;
use crate::theme::{self, Input, Theme};
use crate::palette;

impl Look {
    /// Takes `chosen` as the accent, with its companions as the theme
    /// finds them: for a picker that shows a colour before it is kept.
    pub fn set_accent(&mut self, chosen: u32) {
        let accent = accent::derive(self.theme.accent, chosen, self.appearance, &self.palette);
        self.chosen_accent = chosen;
        self.accent = accent.fill;
        self.on_accent = accent.on_fill;
        self.accent_text = accent.text;
    }

    /// Radius of a group laid out for `input`.
    pub fn group_radius_for(&self, input: Input) -> f32 {
        let radii = &self.theme.radii;
        let touch = self
            .nested(self.interface_radius, radii.group_inset)
            .max(self.interface_radius * radii.group_share);
        match input {
            Input::Touch => touch,
            Input::Pointer => (touch * radii.pointer_share).max(radii.min),
        }
    }

    /// The corner of a shape set `inset` into a container with corner
    /// `container`: it follows the container's, and keeps the theme's share
    /// of it where the inset would take it all.
    pub fn nested(&self, container: f32, inset: f32) -> f32 {
        let radii = &self.theme.radii;
        (container - inset)
            .max(container * radii.nested_share)
            .max(radii.min)
    }
}

/// The theme [`Look::load`] last gave, which a watch made next starts from.
pub(crate) fn last_loaded() -> MutexGuard<'static, Option<&'static Theme>> {
    static LOADED: Mutex<Option<&'static Theme>> = Mutex::new(None);
    LOADED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The id the settings name a theme by, if any, and the theme it gives now.
pub(crate) fn chosen_now() -> (Option<String>, &'static Theme) {
    let id = settings()["appearance"]["theme"]
        .as_str()
        .map(str::to_owned);
    let theme = chosen_theme(id.as_deref());
    (id, theme)
}

/// The theme `id` names; Denial's own when there is none, or when no theme
/// has that id, which is said once.
pub(crate) fn chosen_theme(id: Option<&str>) -> &'static Theme {
    static UNKNOWN: std::sync::Once = std::sync::Once::new();
    let Some(id) = id else {
        return &theme::DENIAL;
    };
    theme::by_id(id).unwrap_or_else(|| {
        UNKNOWN.call_once(|| log::warn!("no theme {id:?}; Denial's own look instead"));
        &theme::DENIAL
    })
}
