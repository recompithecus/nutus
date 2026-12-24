//! What stands on a fill the theme sets: the fill with the inks that read on
//! it. A theme may fill a control with its own text colour, so an ink is never
//! put on a control by hand: it is asked of the control's [`Ground`].
//!
//! An ink is the theme's own while it reaches 3:1 on the fill as drawn, over
//! any of the theme's surfaces, else the stronger of the dark and the light
//! ink. A fill that comes and goes under a row, whose words are drawn
//! elsewhere, is thinned instead until they read.

use denial_look::theme::Fill;
use denial_look::{
    Look, READS, SHADE, alpha_that_reads, contrast, lerp_rgb, palette, reads_on, warning_on,
};
use gpui::{Hsla, Styled};

use crate::{color, solid};

/// A fill and what reads on it.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    fill: Hsla,
    /// The fill's colour over each surface it may be drawn on.
    drawn: [u32; 3],
    ink: u32,
    secondary: u32,
    /// Whether an ink of the theme's gave way on it.
    gave_way: bool,
    /// Whether the theme is Denial's own, whose marks are as they were drawn.
    denial: bool,
}

/// The fill of a control inside an island or group, with its inks.
pub fn control(look: &Look) -> Ground {
    Ground::of(look, look.theme.states.control)
}

/// What a control inside an island or group can be drawn over.
fn surfaces(look: &Look) -> [u32; 3] {
    let palette = &look.palette;
    [palette.raised, palette.panel, palette.canvas]
}

impl Ground {
    /// `fill` on one of the theme's surfaces.
    pub fn of(look: &Look, fill: Fill) -> Self {
        Self::over(look, fill, surfaces(look))
    }

    /// `rgb` at `alpha` on one of the theme's surfaces, as a glass group is.
    pub fn tinted(look: &Look, rgb: u32, alpha: f32) -> Self {
        Self::drawn_as(look, rgb, alpha, surfaces(look))
    }

    /// `fill` on this one, as a picked option in its track.
    pub fn with(&self, look: &Look, fill: Fill) -> Self {
        Self::over(look, fill, self.drawn)
    }

    fn over(look: &Look, fill: Fill, under: [u32; 3]) -> Self {
        let (rgb, alpha) = fill.resolve(&look.palette, look.accent);
        Self::drawn_as(look, rgb, alpha, under)
    }

    fn drawn_as(look: &Look, rgb: u32, alpha: f32, under: [u32; 3]) -> Self {
        let drawn = under.map(|under| lerp_rgb(under, rgb, alpha));
        let palette = &look.palette;
        let ink = reads_on(palette.foreground, &drawn);
        let secondary = reads_on(palette.secondary, &drawn);
        Self {
            fill: color(rgb, alpha),
            drawn,
            ink,
            secondary,
            gave_way: (ink, secondary) != (palette.foreground, palette.secondary),
            denial: look.theme.id == denial_look::theme::DENIAL.id,
        }
    }

    /// The fill alone, for something nothing is written on: a track, the
    /// place of a picture.
    pub fn bare(&self) -> Hsla {
        self.fill
    }

    /// Text and glyphs.
    pub fn ink(&self) -> Hsla {
        solid(self.ink)
    }

    /// Quieter text and glyphs, and a placeholder.
    pub fn secondary(&self) -> Hsla {
        solid(self.secondary)
    }

    /// `ink`, another of the theme's, such as the error's, or what reads.
    pub fn reads(&self, ink: u32) -> u32 {
        reads_on(ink, &self.drawn)
    }

    /// A warning on it, such as Caps Lock's.
    pub fn warning(&self, look: &Look) -> Hsla {
        solid(warning_on(look.theme, self.drawn[0]))
    }

    /// What stands out on it in a colour of its own, as a cursor or a
    /// telling glyph does: `ink`, unless it does not read here.
    pub fn mark(&self, ink: Hsla) -> Hsla {
        let reads = |&under: &u32| contrast(rgb(ink), under) >= READS;
        match self.denial || (!self.gave_way && self.drawn.iter().all(reads)) {
            true => ink,
            false => self.ink(),
        }
    }

    /// Its fill while it is pressed or under a pointer: `own`, what the theme
    /// has for it, unless its inks were chosen for this fill; then a shade of
    /// it on which they still read.
    pub fn lit(&self, own: Hsla) -> Hsla {
        if !self.gave_way {
            return own;
        }
        let (light, dark) = (palette::DARK.foreground, palette::LIGHT.foreground);
        let shades = [dark, light].map(|toward| lerp_rgb(self.drawn[0], toward, SHADE));
        let reads = |shade: &u32| {
            [self.ink, self.secondary]
                .iter()
                .all(|&ink| contrast(ink, *shade) >= READS)
        };
        solid(shades.into_iter().find(reads).unwrap_or(self.drawn[0]))
    }
}

/// `ink` at `alpha` as words are written on `ground`: more of it where it
/// would not reach 3:1 as it is painted. Denial's own is as it was drawn.
pub fn quieter(look: &Look, ink: u32, alpha: f32, ground: u32) -> Hsla {
    if look.theme.id == denial_look::theme::DENIAL.id {
        return color(ink, alpha);
    }
    color(ink, alpha_that_reads(ink, alpha, ground, READS))
}

/// How much of a field's accent lies under the text that is selected.
const SELECTED: f32 = 0.35;

/// The fill of selected text: thinned until the text reads on it.
pub(crate) fn selection(look: &Look, accent: Hsla, on_control: bool) -> Hsla {
    if look.theme.id == denial_look::theme::DENIAL.id {
        return accent.opacity(SELECTED);
    }
    let over = rgb(accent);
    let ground = control(look);
    let (under, ink) = match on_control {
        true => (ground.drawn, ground.ink),
        false => (surfaces(look), look.palette.foreground),
    };
    let reads = |alpha| {
        let on = |&under: &u32| contrast(ink, lerp_rgb(under, over, alpha)) >= READS;
        under.iter().all(on)
    };
    accent.opacity(thinned(SELECTED, 0.0, reads))
}

/// An opaque colour as it is written.
fn rgb(colour: Hsla) -> u32 {
    let rgb = colour.to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b)
}

/// Puts an element on a [`Ground`].
pub trait Grounded: Styled + Sized {
    /// Fills it with `ground`, and gives its text the ink that reads there.
    fn grounded(self, ground: Ground) -> Self {
        self.bg(ground.bare()).text_color(ground.ink())
    }
}

impl<E: Styled> Grounded for E {}

/// `alpha`, or as much of it, down to `least`, as `reads` says can be read on.
pub(crate) fn thinned(mut alpha: f32, least: f32, reads: impl Fn(f32) -> bool) -> f32 {
    while alpha > least && !reads(alpha) {
        alpha = (alpha - SHADE / 6.0).max(least);
    }
    alpha
}

/// `fill` as it is drawn under a row: its words and details read on it.
pub(crate) fn under_words(look: &Look, fill: Fill) -> Hsla {
    let (rgb, alpha) = fill.resolve(&look.palette, look.accent);
    tint(look, rgb, alpha)
}

/// `rgb` at `alpha` under a row or a card, thinned until its words and its
/// details read on it.
pub fn tint(look: &Look, rgb: u32, alpha: f32) -> Hsla {
    let palette = &look.palette;
    let alpha = thinned(alpha, 0.0, |alpha| {
        surfaces(look).iter().all(|&under| {
            let drawn = lerp_rgb(under, rgb, alpha);
            [palette.foreground, palette.secondary, palette.tertiary]
                .iter()
                .all(|&ink| contrast(ink, drawn) >= READS)
        })
    });
    color(rgb, alpha)
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
