//! The accent and the two colours that go with it, by the theme's
//! [`AccentRule`]: the colour drawn on it, and the colour of accent text.

use crate::color::readable_toward;
use crate::palette::Palette;
use crate::theme::AccentRule;
use crate::{Appearance, contrast, on, reads_on};

/// The accent's colours as an app paints them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    /// What is filled in the accent.
    pub fill: u32,
    /// Text and glyphs on that fill.
    pub on_fill: u32,
    /// Text in the accent on the app's surfaces.
    pub text: u32,
}

/// The light appearance draws the accent as a deep, quiet tone of its hue.
const LIGHT_SATURATION: f32 = 0.30;
const LIGHT_LIGHTNESS: f32 = 0.45;
/// Text on the accent in the dark appearance: a deep tone of its hue.
const ON_SATURATION: f32 = 0.55;
const ON_LIGHTNESS: f32 = 0.20;
const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;

/// The accent `chosen` gives in `appearance`, by `rule`.
pub fn derive(rule: AccentRule, chosen: u32, appearance: Appearance, palette: &Palette) -> Accent {
    match rule {
        AccentRule::Readable => Accent {
            fill: chosen,
            on_fill: on(chosen),
            text: reads_on(
                readable_toward(chosen, palette.foreground, palette.canvas),
                &[palette.canvas, palette.raised, palette.panel],
            ),
        },
        AccentRule::Floor { ratio } => {
            let (hue, saturation, _) = to_hsl(chosen);
            let (fill, on_fill) = match appearance {
                Appearance::Dark => {
                    let fill = meet(chosen, palette.control, ratio, 1.0);
                    let deep = from_hsl(hue, saturation.min(ON_SATURATION), ON_LIGHTNESS);
                    (fill, meet(deep, fill, ratio, -1.0))
                }
                Appearance::Light => {
                    let quiet = from_hsl(hue, saturation.min(LIGHT_SATURATION), LIGHT_LIGHTNESS);
                    (meet(quiet, palette.control, ratio, -1.0), WHITE)
                }
            };
            // A theme may ask for a ratio nothing can be read at.
            let surfaces = [
                palette.canvas,
                palette.raised,
                palette.panel,
                palette.control,
            ];
            Accent {
                fill,
                on_fill: reads_on(on_fill, &[fill]),
                text: reads_on(fill, &surfaces),
            }
        }
    }
}

/// `color` moved in lightness, its hue and saturation kept, `direction` up
/// (1) or down (-1), until it reaches `ratio` against `ground`.
fn meet(color: u32, ground: u32, ratio: f32, direction: f32) -> u32 {
    if contrast(color, ground) >= ratio {
        return color;
    }
    let (hue, saturation, lightness) = to_hsl(color);
    (1..=100)
        .map(|step| {
            from_hsl(
                hue,
                saturation,
                (lightness + direction * step as f32 / 100.0).clamp(0.0, 1.0),
            )
        })
        .find(|moved| contrast(*moved, ground) >= ratio)
        .unwrap_or(if direction > 0.0 { WHITE } else { BLACK })
}

/// Hue in degrees, saturation and lightness from 0 to 1.
pub fn to_hsl(rgb: u32) -> (f32, f32, f32) {
    let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
    let (r, g, b) = (channel(16), channel(8), channel(0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let lightness = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, lightness);
    }
    let d = max - min;
    let saturation = if lightness > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let hue = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (hue * 60.0, saturation, lightness)
}

/// The colour of a hue in degrees, a saturation and a lightness.
pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> u32 {
    let a = saturation * lightness.min(1.0 - lightness);
    let f = |n: f32| {
        let k = (n + hue / 30.0) % 12.0;
        let v = lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        ((v * 255.0).round().clamp(0.0, 255.0)) as u32
    };
    (f(0.0) << 16) | (f(8.0) << 8) | f(4.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette;

    #[test]
    fn hsl_goes_there_and_back() {
        for rgb in [0xD0BCFF, 0xA9C8A2, 0x343A45, 0xFFFFFF, 0x000000, 0xD2453B] {
            let (h, s, l) = to_hsl(rgb);
            let back = from_hsl(h, s, l);
            for shift in [16, 8, 0] {
                let (a, b) = ((rgb >> shift) & 0xFF, (back >> shift) & 0xFF);
                assert!(a.abs_diff(b) <= 1, "{rgb:06x} came back as {back:06x}");
            }
        }
    }

    #[test]
    fn readable_keeps_the_chosen_fill() {
        let accent = derive(
            AccentRule::Readable,
            0xD0BCFF,
            Appearance::Dark,
            &palette::DARK,
        );
        assert_eq!(accent.fill, 0xD0BCFF);
        assert_eq!(accent.on_fill, on(0xD0BCFF));
    }

    #[test]
    fn a_floor_lifts_a_dark_accent_until_it_reads_on_the_control_tier() {
        let mut cool = palette::DARK;
        cool.control = 0x343A45;
        let rule = AccentRule::Floor { ratio: 4.5 };
        for chosen in [0x3B4AA6, 0x112233, 0xD0BCFF, 0xFF0000] {
            let accent = derive(rule, chosen, Appearance::Dark, &cool);
            assert!(contrast(accent.fill, cool.control) >= 4.5, "{chosen:06x}");
            assert!(contrast(accent.on_fill, accent.fill) >= 4.5, "{chosen:06x}");
            assert_eq!(accent.text, accent.fill);
        }
        // One that already passes is kept as chosen.
        assert_eq!(
            derive(rule, 0xD0BCFF, Appearance::Dark, &cool).fill,
            0xD0BCFF
        );
    }

    #[test]
    fn a_floor_deepens_a_light_accent_and_puts_white_on_it() {
        let mut light = palette::LIGHT;
        light.control = 0xDCDCE6;
        let accent = derive(
            AccentRule::Floor { ratio: 4.5 },
            0xD0BCFF,
            Appearance::Light,
            &light,
        );
        assert!(contrast(accent.fill, light.control) >= 4.5);
        assert_eq!(accent.on_fill, WHITE);
    }
}
