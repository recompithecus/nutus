//! The look an app takes from Denial's settings.

use crate::{Appearance, Look};
use crate::accent;
use crate::theme::{Ink, Input};
use crate::palette;

impl Look {
    /// The colour of a warning: something runs out soon, or unused. The
    /// error colour is for what has gone wrong.
    pub fn warning(&self) -> u32 {
        match self.appearance {
            Appearance::Dark => palette::WARNING_DARK,
            Appearance::Light => palette::WARNING_LIGHT,
        }
    }

    /// Takes `chosen` as the accent, with its companions as the theme
    /// finds them: for a picker that shows a colour before it is kept.
    pub fn set_accent(&mut self, chosen: u32) {
        let accent = accent::derive(self.theme.accent, chosen, self.appearance, &self.palette);
        self.chosen_accent = chosen;
        self.accent = accent.fill;
        self.on_accent = accent.on_fill;
        self.accent_text = accent.text;
    }

    /// The size of text that Denial's own look draws at `own`: the theme's
    /// role for it. Text larger than a heading is its app's own, as a clock's
    /// time is.
    pub fn text_size(&self, own: f32) -> f32 {
        self.theme.text_size(own)
    }

    /// The weight of text that Denial's own look draws at `own`: a theme with
    /// roles has one for the names you act on and one for the rest.
    pub fn text_weight(&self, own: f32) -> f32 {
        let weights = &self.theme.weights;
        match (self.theme.parts.roles, own) {
            (false, _) => own,
            (true, 500.0..) => weights.medium,
            (true, _) => weights.regular,
        }
    }

    /// The colour of `ink`.
    pub fn ink(&self, ink: Ink) -> u32 {
        match ink {
            Ink::Accent => self.accent_text,
            Ink::Foreground => self.palette.foreground,
            Ink::Secondary => self.palette.secondary,
            Ink::Tertiary => self.palette.tertiary,
        }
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
        self.theme.radii.nested(container, inset)
    }
}
