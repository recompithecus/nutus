//! The settings a theme takes over. One that says what its surfaces are made
//! of (`surfaces`, opaque or glass) decides that whatever the user's Surfaces
//! is, so that row shows the theme's pick, and it and every row that only
//! matters for another material are faint and still. The reason is said once:
//! by the card when it holds nothing else, by the row where only some are
//! taken over; a screen reader has it on each.
//! The user's own values stay in Denial's document, shown where they were,
//! and apply again under a theme that leaves `surfaces` out.
//!
//! A row belongs here by its `only`: the catalog marks each glass and blur
//! setting with the options of Surfaces it goes with.

use std::rc::Rc;

use denial_look::theme::Surfaces;
use denial_look::words::{fill, tr};
use denial_look_gpui::say;
use gpui::{Context, Div, Role, SharedString, Stateful, Toggled, div, prelude::*, px};

use super::Settings;
use crate::catalog::{self, Item, Kind, Section};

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
    /// The theme's pick has no use for any row that goes with a material.
    all: bool,
}

impl Reasons {
    pub(super) fn of(name: Option<&SharedString>, surfaces: Option<Surfaces>) -> Self {
        let all = option_of(surfaces).is_some_and(|picked| {
            !catalog::items().any(|(_, _, item)| {
                goes_with(item).is_some_and(|options| options.contains(&picked))
            })
        });
        let name = name.map_or(tr("The theme"), |name| name.as_ref());
        Self {
            sets: fill("{name} sets this", &[("name", name)]).into(),
            unused: fill("Not used with {name}", &[("name", name)]).into(),
            all,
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

/// The options of Surfaces `item` goes with, if it is a material's.
fn goes_with(item: &Item) -> Option<&'static [usize]> {
    item.only
        .and_then(|(key, options)| (key == MATERIAL).then_some(options))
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
            return self.theme_sets_surfaces();
        }
        let options = goes_with(item)?;
        (!options.contains(&picked)).then(|| self.themes.reasons.unused.clone())
    }

    /// Whether the card `item` is in says why for all it holds.
    pub(super) fn said_by_card(&self, item: &Item) -> bool {
        self.themes.reasons.all && goes_with(item).is_some()
    }

    /// Why nothing in the card of `sections` can be changed, if it is so.
    pub(super) fn unused_card(&self, sections: &[Section]) -> Option<SharedString> {
        let mut items = sections.iter().flat_map(|section| section.items);
        items
            .all(|item| self.said_by_card(item))
            .then(|| self.themes.reasons.unused.clone())
    }

    /// `item`'s row where it says itself why it is still: its name and its
    /// control faint, the reason as easy to read as any detail.
    pub(super) fn taken_row(
        &self,
        item: &'static Item,
        why: SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let faint = self.theme().states.disabled;
        let space = &self.theme().space;
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(self.m(space.gap_line)))
            .child(self.title_text(item.title).opacity(faint))
            .child(self.body_text(why, self.ink3()));
        let line = div()
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(words);
        let row = self.frame_lit(item.key, false).flex().flex_col();
        let gap = self.m(space.gap_control);
        match item.kind {
            Kind::Toggle(_) => row.child(line.child(self.toggle(self.on(item)).opacity(faint))),
            Kind::Slider(_) => {
                let level = self.level(item);
                let shown = self.value(self.level_label(item, level)).opacity(faint);
                let slider = self
                    .slider(
                        item.key.into(),
                        (level, None),
                        false,
                        cx,
                        Rc::new(|_, _, _, _| {}),
                    )
                    .mt(px(self.slider_reach(gap)))
                    .opacity(faint);
                row.child(line.child(shown))
                    .child(slider)
                    .mb(px(self.slider_reach(0.0)))
            }
            Kind::Segmented(options, _) => {
                let picked = self.picked_now(item).unwrap_or(options.len());
                let segments = self.segmented(options, picked, false, cx, Rc::new(|_, _, _, _| {}));
                row.gap(px(gap)).child(line).child(segments.opacity(faint))
            }
            Kind::Choice(..) | Kind::Opens | Kind::Info(_) | Kind::Action(_) => row.child(line),
        }
    }

    /// Why the theme picks the surfaces, while it does.
    pub(super) fn theme_sets_surfaces(&self) -> Option<SharedString> {
        self.theme_material()
            .map(|_| self.themes.reasons.sets.clone())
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
        row: Stateful<Div>,
        item: &Item,
        why: SharedString,
    ) -> Stateful<Div> {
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
