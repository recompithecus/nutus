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
    APART, FAINT_READS, Look, READS, SELECTED, SHADE, TOLD, VEILS, alpha_that_reads, away_from, contrast,
    inks_apart, lerp_rgb, palette, reads_on, warning_on,
};
use gpui::{Hsla, Styled};

use crate::{color, solid};

/// A fill and what reads on it.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    fill: Hsla,
    /// The surfaces it may be drawn on, and its colour over each.
    under: [u32; 3],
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
            under,
            drawn,
            ink,
            secondary,
            gave_way: (ink, secondary) != (palette.foreground, palette.secondary),
            denial: look.theme.id == denial_look::theme::DENIAL.id,
        }
    }

    /// The same with `ink` on it.
    pub fn inked(self, ink: u32) -> Self {
        Self {
            ink,
            secondary: ink,
            ..self
        }
    }

    /// The user's accent, with what is written on it.
    pub fn accent(look: &Look) -> Self {
        Self::of(look, Fill::Accent).inked(look.on_accent)
    }

    /// The fill of what is on, with its ink, beside `off`; both stand on
    /// `under`. It is the theme's own while the two can be told apart, by their
    /// fills or by their inks. Else it is a veil of the ink, as light as shows,
    /// and where none leaves the ink readable the two change places: the ink is
    /// the fill, and the ground's colour is written on it. The shell has the
    /// same rule. Denial's own look is as it was.
    pub(crate) fn told_from(self, look: &Look, off: &Self, under: [u32; 3]) -> Self {
        let apart = |on: &Self, least: f32| {
            let mut places = on.drawn.iter().zip(off.drawn).zip(under);
            places.all(|((&on, off), under)| {
                contrast(on, off) >= least && contrast(on, under) >= least
            })
        };
        let reads = |on: &Self| on.drawn.iter().all(|&fill| contrast(on.ink, fill) >= READS);
        let own = reads(&self) && (apart(&self, TOLD) || inks_apart(self.ink, off.ink));
        if self.denial || own {
            return self;
        }
        let ink = reads_on(look.palette.foreground, &under);
        let whole = Self::drawn_as(look, ink, 1.0, under);
        veils()
            .map(|share| Self::drawn_as(look, ink, share, under).inked(ink))
            .find(|veil| apart(veil, APART) && reads(veil))
            .unwrap_or(whole.inked(reads_on(under[0], &whole.drawn)))
    }

    /// The fill as it is drawn on the first of its surfaces, opaque.
    pub(crate) fn opaque(&self) -> u32 {
        self.drawn[0]
    }

    /// Where it is drawn, for what stands on it.
    pub(crate) fn drawn(&self) -> [u32; 3] {
        self.drawn
    }

    /// The surfaces it stands on.
    pub(crate) fn under(&self) -> [u32; 3] {
        self.under
    }

    /// The fill alone, for something nothing is written on: a track, the
    /// place of a picture.
    pub fn bare(&self) -> Hsla {
        self.fill
    }

    pub(crate) fn ink_rgb(&self) -> u32 {
        self.ink
    }

    /// Text and glyphs.
    pub fn ink(&self) -> Hsla {
        solid(self.ink)
    }

    /// Quieter text and glyphs, and a placeholder.
    pub fn secondary(&self) -> Hsla {
        solid(self.secondary)
    }

    /// `look` for what stands on it: a field, a chip or a group whose glyphs,
    /// words and buttons take their inks of a look. Each ink is the theme's own
    /// where it reads here, else what does. By custom it is called `on`, which
    /// the guard over the controls' inks knows (`denial-look/tests/control_inks.rs`).
    pub fn look(&self, look: &Look) -> Look {
        let mut on = look.clone();
        if self.denial {
            return on;
        }
        on.palette.foreground = self.ink;
        on.palette.secondary = self.secondary;
        on.palette.tertiary = self.reads(look.palette.tertiary);
        on.palette.error = self.reads(look.palette.error);
        on.palette.success = self.reads(look.palette.success);
        on.accent_text = self.reads(look.accent_text);
        on
    }

    /// Whether `alpha` of `rgb` over it, as on a picked row, can be told from it.
    pub fn shows(&self, rgb: u32, alpha: f32) -> bool {
        let told = |&under: &u32| contrast(lerp_rgb(under, rgb, alpha), under) >= TOLD;
        self.denial || self.drawn.iter().all(told)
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

    /// The same with a mark of its own colour on it, as [`Ground::mark`] draws
    /// it: a press is then judged by that mark.
    pub fn marked(self, ink: Hsla) -> Self {
        let mark = rgb(self.mark(ink));
        self.inked(mark)
    }

    /// Its fill while it is pressed, held or under a pointer, which takes the
    /// place of its own: `own`, what the theme has for it, where its inks read
    /// on that as it is painted; else a shade of its own fill on which they do.
    pub fn lit(&self, own: Hsla) -> Hsla {
        self.while_lit(own, self.under)
    }

    /// As [`Ground::lit`], for a state that is drawn over it, as on a segment
    /// that has no fill in its track.
    pub fn lit_over(&self, own: Hsla) -> Hsla {
        self.while_lit(own, self.drawn)
    }

    fn while_lit(&self, own: Hsla, under: [u32; 3]) -> Hsla {
        let over = |under| lerp_rgb(under, rgb(own), own.a);
        let read = |fill: u32| {
            let inks = [self.ink, self.secondary];
            inks.iter().all(|&ink| contrast(ink, fill) >= READS)
        };
        if self.denial || (!self.gave_way && under.map(over).into_iter().all(read)) {
            return own;
        }
        let (light, dark) = (palette::DARK.foreground, palette::LIGHT.foreground);
        let shades = [dark, light].map(|toward| lerp_rgb(self.drawn[0], toward, SHADE));
        let shade = shades.into_iter().find(|&shade| read(shade));
        solid(shade.unwrap_or(self.drawn[0]))
    }

    /// Whether one that has the ink of this and `fills`, as they are painted,
    /// can be told from `other` as it rests.
    fn told_beside(&self, fills: [u32; 3], other: &Self, least: f32) -> bool {
        let mut places = fills.into_iter().zip(other.drawn);
        places.all(|(fill, rest)| contrast(fill, rest) >= least)
            || inks_apart(self.ink, other.ink)
    }

    /// As [`Ground::lit`], for one of two that say which is picked: in every
    /// state it can still be told from `other` as that rests. `own`, or a shade
    /// that can, else `rest`, the fill it has over `under` anyway. The two are
    /// told apart at rest ([`Ground::told_from`]), so that always shows.
    pub(crate) fn lit_beside(
        &self,
        own: Hsla,
        other: &Self,
        under: [u32; 3],
        rest: Hsla,
    ) -> Hsla {
        let lit = self.while_lit(own, under);
        if self.denial {
            return lit;
        }
        let shows = |fill: Hsla| {
            let least = if fill == own { TOLD } else { APART };
            let fills = under.map(|under| lerp_rgb(under, rgb(fill), fill.a));
            let read = |&fill: &u32| {
                [self.ink, self.secondary].iter().all(|&ink| contrast(ink, fill) >= READS)
            };
            fills.iter().all(read) && self.told_beside(fills, other, least)
        };
        let shade = |toward| solid(lerp_rgb(self.drawn[0], toward, SHADE));
        [
            lit,
            shade(palette::LIGHT.foreground),
            shade(palette::DARK.foreground),
        ]
        .into_iter()
        .find(|&fill| shows(fill))
        .unwrap_or(rest)
    }

    /// What is pressed behind one of two that keeps its own fill over it: `own`
    /// while it can still be read and told from `other` as that rests, else
    /// nothing.
    pub(crate) fn backed_beside(&self, own: Hsla, other: &Self) -> Hsla {
        let behind = |under| lerp_rgb(under, rgb(own), own.a);
        let over = |under| lerp_rgb(behind(under), rgb(self.fill), self.fill.a);
        let fills = self.under.map(over);
        let reads = fills.iter().all(|&fill| contrast(self.ink, fill) >= READS);
        match self.denial || (reads && self.told_beside(fills, other, TOLD)) {
            true => own,
            false => own.opacity(0.0),
        }
    }

    /// `ink` for words that stay as they are while layers come and go over it:
    /// itself where it reads under each of `states`, the layers of one state
    /// from the lowest up, and with none; else what reads best on the worst.
    pub fn reads_through(&self, ink: u32, states: &[&[(u32, f32)]]) -> u32 {
        if self.denial {
            return ink;
        }
        let painted = states.iter().flat_map(|layers| {
            self.drawn.map(|ground| {
                let over = |under, &(rgb, alpha): &(u32, f32)| lerp_rgb(under, rgb, alpha);
                layers.iter().fold(ground, over)
            })
        });
        let painted: Vec<u32> = self.drawn.into_iter().chain(painted).collect();
        reads_on(ink, &painted)
    }

    /// As [`Ground::reads_through`], for words that lie still most of the time:
    /// `ink` stays where it reads under `rest` and is not lost under any of
    /// `lit`, the states that a finger or a pointer brings.
    pub fn reads_at_rest(
        &self,
        ink: u32,
        rest: &[(u32, f32)],
        lit: &[&[(u32, f32)]],
    ) -> u32 {
        let holds = |layers: &[(u32, f32)], least: f32| {
            self.drawn.iter().all(|&ground| {
                let over = |under, &(rgb, alpha): &(u32, f32)| lerp_rgb(under, rgb, alpha);
                contrast(ink, layers.iter().fold(ground, over)) >= least
            })
        };
        if holds(rest, READS) && lit.iter().all(|layers| holds(layers, FAINT_READS)) {
            return ink;
        }
        let states: Vec<_> = std::iter::once(rest).chain(lit.iter().copied()).collect();
        self.reads_through(ink, &states)
    }
}

/// The veils tried in the place of a fill that does not show, lightest first.
fn veils() -> impl Iterator<Item = f32> {
    let [least, most] = VEILS;
    let step = least / 2.0;
    let count = ((most - least) / step) as u32;
    // As it is painted: an alpha is one of 256.
    (0..=count).map(move |ix| ((least + step * ix as f32) * 255.0).round() / 255.0)
}

/// What is under a selected row while it is pressed: `pressed`, while the row
/// can be told by it from one that is not selected, else what it has anyway.
pub(crate) fn selected_pressed(look: &Look, pressed: Hsla) -> Hsla {
    let shows = surfaces(look).iter().all(|&under| {
        contrast(lerp_rgb(under, rgb(pressed), pressed.a), under) >= TOLD
    });
    match look.theme.id == denial_look::theme::DENIAL.id || shows {
        true => pressed,
        false => selected(look),
    }
}

/// What is under a selected row: the theme's own fill while it shows, else a
/// veil that does and leaves the row's words readable, toward its text or away
/// from it. The quietest words give way first where no veil keeps them all.
pub(crate) fn selected(look: &Look) -> Hsla {
    let own = under_words(look, look.theme.states.selected);
    let palette = &look.palette;
    let drawn = |rgb: u32, alpha: f32| surfaces(look).map(|under| lerp_rgb(under, rgb, alpha));
    let shows = |fills: [u32; 3], least: f32| {
        let mut places = fills.into_iter().zip(surfaces(look));
        places.all(|(fill, under)| contrast(fill, under) >= least)
    };
    if look.theme.id == denial_look::theme::DENIAL.id || shows(drawn(rgb(own), own.a), TOLD) {
        return own;
    }
    let mark = look.ink(look.theme.parts.mark);
    let words = [palette.foreground, mark, palette.secondary, palette.tertiary];
    let away = away_from(palette.foreground);
    let veil = (1..=words.len()).rev().find_map(|count| {
        let read = |fills: [u32; 3]| {
            let mut inks = words[..count].iter();
            inks.all(|&ink| fills.iter().all(|&fill| contrast(ink, fill) >= READS))
        };
        [palette.foreground, away].into_iter().find_map(|toward| {
            let share = veils().find(|&share| {
                let fills = drawn(toward, share);
                shows(fills, APART) && read(fills)
            });
            share.map(|share| color(toward, share))
        })
    });
    veil.unwrap_or(own)
}

/// `ink` at `alpha` as words are written on `ground`: more of it where it
/// would not reach 3:1 as it is painted. Denial's own is as it was drawn.
pub fn quieter(look: &Look, ink: u32, alpha: f32, ground: u32) -> Hsla {
    if look.theme.id == denial_look::theme::DENIAL.id {
        return color(ink, alpha);
    }
    color(ink, alpha_that_reads(ink, alpha, ground, READS))
}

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
    if look.theme.id == denial_look::theme::DENIAL.id {
        return color(rgb, alpha);
    }
    let palette = &look.palette;
    let mark = look.ink(look.theme.parts.mark);
    let alpha = thinned(alpha, 0.0, |alpha| {
        surfaces(look).iter().all(|&under| {
            let drawn = lerp_rgb(under, rgb, alpha);
            let reads = |&ink: &u32| contrast(ink, drawn) >= READS;
            // A row may be written in these: to delete, or to add one. One that
            // does not read at rest is no reason to show no press.
            let coloured = [palette.error, look.accent_text];
            let mut coloured = coloured.iter().filter(|&&ink| contrast(ink, under) >= READS);
            [palette.foreground, palette.secondary, palette.tertiary, mark]
                .iter()
                .all(reads)
                && coloured.all(reads)
        })
    });
    color(rgb, alpha)
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "held_tests.rs"]
mod held_tests;
