//! The caution tone, in one place: private details are exposed now, take
//! care. Denial's shell already has it as `performanceWarning`
//! (`shell_color_scheme.dart`): #FFCC66 in the dark appearance, #7A5900 in
//! the light one. It is not an error and not destructive, because nothing
//! has gone wrong, and it is not a new colour. Three uses, from round 2
//! (option A) of the concept: the check's title "3 private details" with a
//! shield in the tone, the chosen Share hidden segment filled with it, and
//! the found chip's shield in the tone with Review filled. Once the details
//! are hidden, nothing uses the tone: the concern is gone.

use denial_look::theme::Fill;
use denial_look::{Look, contrast, on};
use denial_look_gpui::{Ground, solid};
use gpui::{Hsla, Styled, Svg};

use super::icons::{Glyph, glyph};

/// The tone in the dark and in the light appearance.
pub const CAUTION_DARK: u32 = 0xFFCC66;
pub const CAUTION_LIGHT: u32 = 0x7A5900;

/// The tone for this look: the dark one on a dark canvas.
pub fn tone(look: &Look) -> u32 {
    let (dark, light) = (denial_look::palette::DARK.canvas, denial_look::palette::LIGHT.canvas);
    if contrast(look.palette.canvas, dark) <= contrast(look.palette.canvas, light) { CAUTION_DARK } else { CAUTION_LIGHT }
}

/// The tone as a fill.
pub fn fill(look: &Look) -> Hsla {
    solid(tone(look))
}

/// Text and icons on the fill.
pub fn ink(look: &Look) -> Hsla {
    solid(on(tone(look)))
}

/// The tone as text and marks on an island, a sheet or the window, or what
/// reads there where a theme has its colour.
pub fn text(look: &Look) -> Hsla {
    Ground::of(look, Fill::Clear).mark(fill(look))
}

/// The shield with an alert, in `ink`: the tone where it reads on its ground.
pub fn shield(ink: Hsla, size: f32) -> Svg {
    glyph(Glyph::ShieldAlert, size, ink)
}

/// A control filled with the tone: Share hidden, the chip's Review.
pub fn filled<E: Styled>(element: E, look: &Look) -> E {
    element.bg(fill(look)).text_color(ink(look))
}

#[cfg(test)]
mod tests {
    use super::*;
    use denial_look::palette::{DARK, LIGHT};

    #[test]
    fn the_tone_takes_text_and_reads_on_its_canvas() {
        for (fill, canvas) in [(CAUTION_DARK, DARK.canvas), (CAUTION_LIGHT, LIGHT.canvas)] {
            assert!(contrast(on(fill), fill) >= 4.5, "ink on {fill:06x}");
            assert!(contrast(fill, canvas) >= 4.5, "{fill:06x} on its canvas");
        }
    }
}
