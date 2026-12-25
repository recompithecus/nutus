//! Color arithmetic: mixing, contrast and the text that reads on a fill.

use crate::{ACCENT_TEXT_CONTRAST, palette};

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let from = ((a >> shift) & 0xFF) as f32;
        let to = ((b >> shift) & 0xFF) as f32;
        (lerp(from, to, t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// The text color, dark or light foreground, that reads best on `fill`.
pub fn on(fill: u32) -> u32 {
    let (light, dark) = (palette::DARK.foreground, palette::LIGHT.foreground);
    if contrast(fill, light) >= contrast(fill, dark) {
        light
    } else {
        dark
    }
}

/// The ink for `status`, such as the error colour, written on a tint of itself
/// at `alpha` over `surface`: its own colour while that reaches 3:1 there, else
/// what reads best. The shell has the same rule.
pub fn on_own_tint(status: u32, alpha: f32, surface: u32) -> u32 {
    reads_on(status, &[lerp_rgb(surface, status, alpha)])
}

/// The least contrast of text and glyphs on a fill a theme sets.
pub const READS: f32 = 3.0;
/// How far a filled thing is shaded while it is pressed, where a theme's own
/// press would hide what is on it.
pub const SHADE: f32 = 0.12;
/// A press no stronger than this is Denial's own.
pub const FAINT_PRESS: f32 = crate::PRESSED_FILL;

/// The least contrast of what cannot be used right now, faded as it is.
pub const FAINT_READS: f32 = 1.8;

/// How much of an ink is drawn, `alpha` or more, for it to reach `least` on
/// `ground` as it is painted.
pub fn alpha_that_reads(ink: u32, alpha: f32, ground: u32, least: f32) -> f32 {
    let mut alpha = alpha;
    while alpha < 1.0 && contrast(lerp_rgb(ground, ink, alpha), ground) < least {
        alpha = (alpha + STEP).min(1.0);
    }
    alpha
}

const STEP: f32 = 0.02;

/// Black or white, the one `ink` reads better on.
pub fn away_from(ink: u32) -> u32 {
    let (black, white) = (0x000000, 0xFFFFFF);
    match contrast(ink, black) > contrast(ink, white) {
        true => black,
        false => white,
    }
}

/// How far what is on stands from its ground and from what is off, where a
/// theme's own fill does not show it.
pub const APART: f32 = 1.2;
/// A theme's own fill shows what is on from here: the least two tiers beside
/// each other have in a quiet light theme.
pub const TOLD: f32 = 1.14;
/// The least two weights differ by for a name to look stronger than another.
pub const HEAVIER: f32 = 100.0;
/// The lightest veil that is tried in its place, and the deepest.
pub const VEILS: [f32; 2] = [0.04, 0.6];

/// Whether two inks can be told from each other, in tone or in hue: an accent
/// beside a grey as light as it is.
pub fn inks_apart(a: u32, b: u32) -> bool {
    let channel = |rgb: u32, shift: u32| (rgb >> shift) & 0xFF;
    let apart: u32 = [16, 8, 0]
        .into_iter()
        .map(|shift| channel(a, shift).abs_diff(channel(b, shift)))
        .sum();
    apart >= 51
}

/// How much of its colour a card says good or bad news in.
pub const NEWS_TINT: f32 = 0.16;
/// How much of a field's accent lies under the text that is selected.
pub const SELECTED: f32 = 0.35;

/// What asks for care, such as a time limit or Caps Lock.
pub const WARNING: u32 = 0xF0A030;

/// The colour of a warning drawn on `drawn` in `theme`. No theme sets it, so
/// under any but Denial's own it is held to what the theme's inks are.
pub fn warning_on(theme: &crate::theme::Theme, drawn: u32) -> u32 {
    match theme.id == crate::theme::DENIAL.id {
        true => WARNING,
        false => reads_on(WARNING, &[drawn]),
    }
}

/// `ink` on a fill drawn as each of `drawn`: itself while it reaches
/// [`READS`] on all of them, else the dark or the light foreground, whichever
/// reads better where it reads worst.
pub fn reads_on(ink: u32, drawn: &[u32]) -> u32 {
    let least = |ink: u32| {
        let ratios = drawn.iter().map(|&fill| contrast(ink, fill));
        ratios.fold(f32::INFINITY, f32::min)
    };
    let (light, dark) = (palette::DARK.foreground, palette::LIGHT.foreground);
    match least(ink) >= READS {
        true => ink,
        false if least(light) >= least(dark) => light,
        false => dark,
    }
}

/// `color` moved toward `toward` until it reaches `ACCENT_TEXT_CONTRAST`
/// against `ground`.
pub(crate) fn readable_toward(color: u32, toward: u32, ground: u32) -> u32 {
    let mut shifted = color;
    for _ in 0..8 {
        if contrast(shifted, ground) >= ACCENT_TEXT_CONTRAST {
            break;
        }
        shifted = lerp_rgb(shifted, toward, 0.18);
    }
    shifted
}

pub fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn luminance(rgb: u32) -> f32 {
    let linear = |shift: u32| {
        let c = ((rgb >> shift) & 0xFF) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}
