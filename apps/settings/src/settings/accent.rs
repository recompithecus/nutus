//! The colours the accent's list offers: the ones of the theme in use, each
//! with its dot. The custom colour and its reset are rows of their own.

use std::rc::Rc;

use gpui::{Context, SharedString};

use super::{Dialog, Settings};
use crate::catalog::Item;

impl Settings {
    /// The accent colours the look's theme offers: each its name and ARGB.
    pub(super) fn accents(&self) -> &'static [(&'static str, u32)] {
        self.look.theme.accents
    }

    /// What the accent in use is called, when the list has it.
    pub(super) fn accent_name(&self, item: &Item) -> Option<SharedString> {
        let preset = self.picked(item)?.checked_sub(1)?;
        Some(self.accents().get(preset)?.0.into())
    }

    /// The accent's list: a dot of each colour beside its name.
    pub(super) fn choose_accent(&mut self, item: &'static Item, cx: &mut Context<Self>) {
        let picked = self.picked(item);
        let wallpaper = match picked {
            Some(0) => self.look.chosen_accent,
            _ => self.look.palette.tertiary,
        };
        let mut options = vec![(SharedString::from("From wallpaper"), wallpaper)];
        options.extend(
            self.accents()
                .iter()
                .map(|&(name, argb)| (SharedString::from(name), argb & 0xFF_FFFF)),
        );
        let picked = picked.unwrap_or(options.len());
        self.show(
            Dialog::PickColour {
                title: item.title.into(),
                options,
                picked,
                pick: Rc::new(move |this, option, window, cx| {
                    this.pick_option(item, option, window, cx)
                }),
            },
            cx,
        );
    }
}
