//! What the accent's list offers: the wallpaper's colour, the one the theme
//! in use suggests, and the theme's colours, each with its dot. The custom
//! colour and its reset are rows of their own.

use std::rc::Rc;

use denial_look::words::fill;
use gpui::{Context, SharedString};
use serde_json::json;

use super::{Dialog, Settings};
use crate::catalog::Item;
use crate::denial;

/// Accent colours to pick from ([`denial_look::Theme::accents`]): each its
/// name and ARGB.
pub(super) type Presets = &'static [(&'static str, u32)];

/// What the list has besides From wallpaper: whether the theme in use
/// suggests an accent, and its presets.
#[derive(Clone, Copy)]
pub(super) struct Offer {
    pub(super) suggested: bool,
    pub(super) presets: Presets,
}

/// Where the accent comes from, as its list has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AccentChoice {
    Wallpaper,
    /// What the theme in use suggests.
    Theme,
    Preset(usize),
}

impl AccentChoice {
    /// Its place in the list: From wallpaper, the theme's where it suggests
    /// one, the presets.
    pub(super) fn index(self, offer: Offer) -> usize {
        match self {
            AccentChoice::Wallpaper => 0,
            AccentChoice::Theme => 1,
            AccentChoice::Preset(ix) => 1 + usize::from(offer.suggested) + ix,
        }
    }

    pub(super) fn at(index: usize, offer: Offer) -> Option<Self> {
        match (index, offer.suggested) {
            (0, _) => Some(AccentChoice::Wallpaper),
            (1, true) => Some(AccentChoice::Theme),
            (ix, suggested) => {
                let ix = ix - 1 - usize::from(suggested);
                (ix < offer.presets.len()).then_some(AccentChoice::Preset(ix))
            }
        }
    }

    /// What Denial keeps, `custom` as its custom colour (ARGB); none for a
    /// colour the list does not have.
    pub(super) fn from_kept(
        source: Option<&str>,
        custom: Option<u64>,
        offer: Offer,
    ) -> Option<Self> {
        match source {
            Some("theme") if offer.suggested => return Some(AccentChoice::Theme),
            // With no suggestion Denial takes the custom colour, or the
            // wallpaper's where there is none.
            Some("theme") if custom.is_none() => return Some(AccentChoice::Wallpaper),
            Some("custom" | "theme") => {}
            _ => return Some(AccentChoice::Wallpaper),
        }
        let kept = custom?;
        let mut presets = offer.presets.iter();
        let ix = presets.position(|&(_, argb)| u64::from(argb) == kept)?;
        Some(AccentChoice::Preset(ix))
    }
}

impl Settings {
    /// What the look's theme offers.
    pub(super) fn accent_offer(&self) -> Offer {
        Offer {
            suggested: self.look.suggested_accent.is_some(),
            presets: self.look.theme.accents,
        }
    }

    pub(super) fn accent_choice(&self) -> Option<AccentChoice> {
        AccentChoice::from_kept(
            self.kept("appearance.accentSource")
                .and_then(serde_json::Value::as_str),
            self.kept("appearance.customAccentColor")
                .and_then(serde_json::Value::as_u64),
            self.accent_offer(),
        )
    }

    /// What the theme's own accent is called.
    fn theme_accent_name(&self) -> SharedString {
        fill("{name}'s accent", &[("name", &self.theme_name())]).into()
    }

    /// What the accent in use is called, for one of the theme's.
    pub(super) fn accent_name(&self) -> Option<SharedString> {
        match self.accent_choice()? {
            AccentChoice::Wallpaper => None,
            AccentChoice::Theme => Some(self.theme_accent_name()),
            AccentChoice::Preset(ix) => Some(self.look.theme.accents[ix].0.into()),
        }
    }

    /// The accent's list: a dot of each colour beside its name.
    pub(super) fn choose_accent(&mut self, item: &'static Item, cx: &mut Context<Self>) {
        let offer = self.accent_offer();
        let choice = self.accent_choice();
        let wallpaper = match choice {
            Some(AccentChoice::Wallpaper) => self.look.chosen_accent,
            _ => self.look.palette.tertiary,
        };
        let mut options = vec![(SharedString::from("From wallpaper"), wallpaper)];
        if let Some(suggested) = self.look.suggested_accent {
            options.push((self.theme_accent_name(), suggested));
        }
        options.extend(
            offer
                .presets
                .iter()
                .map(|&(name, argb)| (SharedString::from(name), argb & 0xFF_FFFF)),
        );
        self.show(
            Dialog::PickColour {
                title: item.title.into(),
                picked: choice.map_or(options.len(), |choice| choice.index(offer)),
                options,
                // What was listed, whatever the theme is by the time of the tap.
                pick: Rc::new(move |this, option, _, cx| {
                    if let Some(choice) = AccentChoice::at(option, offer) {
                        this.pick_accent(choice, offer.presets, cx);
                    }
                }),
            },
            cx,
        );
    }

    /// Keeps the colour picked in the list.
    fn pick_accent(&mut self, choice: AccentChoice, presets: Presets, cx: &mut Context<Self>) {
        let (source, custom) = match choice {
            AccentChoice::Wallpaper => ("wallpaper", None),
            AccentChoice::Theme => ("theme", None),
            AccentChoice::Preset(ix) => ("custom", Some(presets[ix].1)),
        };
        self.change(
            "Accent colour",
            move |document| {
                denial::put(document, "appearance.accentSource", json!(source));
                if let Some(argb) = custom {
                    denial::put(document, "appearance.customAccentColor", json!(argb));
                }
            },
            cx,
        );
    }
}

#[cfg(test)]
#[path = "accent_tests.rs"]
mod tests;
