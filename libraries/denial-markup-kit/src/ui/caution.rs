//! The caution tone, in one place: private details are exposed now, take
//! care. Denial's `performanceWarning` amber (`Look::caution`), never a new
//! colour. Three uses, from the concept's round 2 (option A): the check's
//! title "3 private details" with a shield in the tone, the chosen Share
//! hidden segment filled with it, and the found chip's shield in the tone
//! with Review filled. Once hidden, nothing is in the tone: the concern is
//! gone.

use denial_look::{Look, on};
use denial_look_gpui::solid;
use gpui::{Hsla, Styled, Svg};

use super::icons::{Glyph, glyph};

/// The tone as a fill.
pub fn fill(look: &Look) -> Hsla {
    solid(look.caution())
}

/// Text and icons on the fill.
pub fn ink(look: &Look) -> Hsla {
    solid(on(look.caution()))
}

/// The tone as text and marks on the window's own ground.
pub fn text(look: &Look) -> Hsla {
    solid(look.caution())
}

/// The shield with an alert, in the tone.
pub fn shield(look: &Look, size: f32) -> Svg {
    glyph(Glyph::ShieldAlert, size, text(look))
}

/// A control filled with the tone: Share hidden, the chip's Review.
pub fn filled<E: Styled>(element: E, look: &Look) -> E {
    element.bg(fill(look)).text_color(ink(look))
}
