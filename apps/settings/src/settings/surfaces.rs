//! The settings a theme takes over. One that says what its surfaces are made
//! of (`surfaces`, opaque or glass) decides that whatever the user's Surfaces
//! is, so that row shows the theme's pick, and it and every row that only
//! matters for another material are faint and still, each with the reason.
//! The user's own values stay in Denial's document, shown where they were,
//! and apply again under a theme that leaves `surfaces` out.
//!
//! A row belongs here by its `only`: the catalog marks each glass and blur
//! setting with the options of Surfaces it goes with.

use denial_look::theme::Surfaces;
use denial_look::words::{fill, tr};
use denial_look_gpui::say;
use gpui::{Role, SharedString, Stateful, Toggled, prelude::*};

use super::Settings;
use crate::catalog::{Item, Kind};

/// The Surfaces row, and its options that a theme can pick.
pub(super) const MATERIAL: &str = "style.material";
const GLASS: usize = 0;
const SOLID: usize = 2;

/// Why the theme's rows are still, by its name: worked out when the theme or
/// its name changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Reasons {
    /// Under Surfaces itself.
    sets: SharedString,
    /// Under what the theme's surfaces have no use for.
    unused: SharedString,
}

impl Reasons {
    pub(super) fn of(name: Option<&SharedString>) -> Self {
        let name = name.map_or(tr("The theme"), |name| name.as_ref());
        Self {
            sets: fill("{name} sets this", &[("name", name)]).into(),
            unused: fill("Not used with {name}", &[("name", name)]).into(),
        }
    }
}

/// The option of Surfaces a theme's `surfaces` stands for.
fn option_of(surfaces: Option<Surfaces>) -> Option<usize> {
    surfaces.map(|surfaces| match surfaces {
        Surfaces::Glass => GLASS,
        Surfaces::Opaque => SOLID,
    })
}

impl Settings {
    /// The option of Surfaces the look's theme has picked, if it has.
    pub(super) fn theme_material(&self) -> Option<usize> {
        option_of(self.look.theme.surfaces)
    }

    /// Why the theme leaves `item` nothing to change; none while the user's
    /// own value counts.
    pub(super) fn taken_over(&self, item: &Item) -> Option<SharedString> {
        let picked = self.theme_material()?;
        if item.key == MATERIAL {
            return Some(self.themes.reasons.sets.clone());
        }
        let (key, options) = item.only?;
        (key == MATERIAL && !options.contains(&picked)).then(|| self.themes.reasons.unused.clone())
    }

    /// The option a choice shows: the theme's for a Surfaces it took over,
    /// else the user's.
    pub(super) fn picked_now(&self, item: &Item) -> Option<usize> {
        self.theme_material()
            .filter(|_| item.key == MATERIAL)
            .or_else(|| self.picked(item))
    }

    /// `row`, which the theme took over, as a screen reader has it: what it
    /// is, its value, that it cannot be changed, and `why`.
    pub(super) fn read_out(
        &self,
        row: Stateful<gpui::Div>,
        item: &Item,
        why: SharedString,
    ) -> Stateful<gpui::Div> {
        let row = row
            .aria_label(say(item.title))
            .aria_description(why)
            .aria_disabled(true);
        match item.kind {
            Kind::Toggle(_) => row.role(Role::Switch).aria_toggled(if self.on(item) {
                Toggled::True
            } else {
                Toggled::False
            }),
            Kind::Slider(_) => row
                .role(Role::Slider)
                .aria_value(self.level_label(item, self.level(item))),
            Kind::Segmented(options, _) | Kind::Choice(options, _) => {
                let shown = self.picked_now(item).and_then(|ix| options.get(ix));
                row.role(Role::RadioGroup)
                    .when_some(shown, |row, shown| row.aria_value(say(*shown)))
            }
            Kind::Opens | Kind::Info(_) | Kind::Action(_) => row.role(Role::Button),
        }
    }
}

#[cfg(test)]
#[path = "surfaces_tests.rs"]
mod tests;
