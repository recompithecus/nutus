//! The tools, the inks and the sizes a mark is made with. Mark inks are
//! content, not chrome: they read on light and dark screenshots alike.

use crate::doc::RedactMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Text,
    Redact,
    Crop,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Pen => "Pen",
            Tool::Marker => "Marker",
            Tool::Arrow => "Arrow",
            Tool::Box => "Box",
            Tool::Text => "Text",
            Tool::Redact => "Redact",
            Tool::Crop => "Crop",
        }
    }

    /// The desk shortcut, after Satty and Flameshot.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Pen => "P",
            Tool::Marker => "M",
            Tool::Arrow => "A",
            Tool::Box => "R",
            Tool::Text => "T",
            Tool::Redact => "B",
            Tool::Crop => "C",
        }
    }

    pub fn has_colour(self) -> bool {
        !matches!(self, Tool::Redact | Tool::Crop)
    }
}

pub struct Ink {
    pub name: &'static str,
    pub rgb: u32,
}

pub const INKS: [Ink; 6] = [
    Ink { name: "Red", rgb: 0xFF453A },
    Ink { name: "Yellow", rgb: 0xFFD60A },
    Ink { name: "Green", rgb: 0x30D158 },
    Ink { name: "Blue", rgb: 0x0A84FF },
    Ink { name: "White", rgb: 0xFFFFFF },
    Ink { name: "Black", rgb: 0x000000 },
];

pub fn ink(index: usize) -> u32 {
    INKS[index.min(INKS.len() - 1)].rgb
}

/// Widths and sizes, capture lp, for the three steps.
pub const PEN_WIDTHS: [f32; 3] = [2.0, 4.0, 8.0];
pub const MARKER_WIDTHS: [f32; 3] = [12.0, 20.0, 32.0];
pub const SHAPE_WIDTHS: [f32; 3] = [2.0, 4.0, 8.0];
pub const TEXT_SIZES: [f32; 3] = [16.0, 24.0, 36.0];
pub const WIDTH_NAMES: [&str; 3] = ["Thin", "Medium", "Thick"];
pub const SIZE_NAMES: [&str; 3] = ["Small", "Medium", "Large"];
pub const STRENGTH_NAMES: [&str; 3] = ["Light", "Medium", "Strong"];

/// The highlighter's alpha: one path, so an overlap never darkens.
pub const MARKER_ALPHA: f32 = 0.4;
/// The halo under pen, arrow, box and plain text: black, or white under
/// black ink, at this alpha.
pub const HALO_ALPHA: f32 = 0.35;

/// Readable ink on a label of `rgb`.
pub fn on_ink(rgb: u32) -> u32 {
    let linear = |shift: u32| {
        let c = ((rgb >> shift) & 0xFF) as f32 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let luminance = 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0);
    if luminance > 0.18 { 0x1C1B1A } else { 0xFFFFFF }
}

/// Crop's aspect choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    Free,
    Original,
    Square,
}

/// What the next mark of each tool is made with.
#[derive(Clone, Debug, PartialEq)]
pub struct Styles {
    pub pen: (usize, usize),
    pub marker: (usize, usize),
    pub arrow: (usize, usize),
    /// Colour, width, filled.
    pub boxes: (usize, usize, bool),
    /// Colour, size, label.
    pub text: (usize, usize, bool),
    pub redact: (RedactMode, usize),
    pub aspect: Aspect,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            pen: (0, 1),
            marker: (1, 1),
            arrow: (0, 1),
            boxes: (0, 1, false),
            text: (0, 1, true),
            redact: (RedactMode::Pixelate, denial_privacy::pixels::DEFAULT_STRENGTH),
            aspect: Aspect::Free,
        }
    }
}

/// A stroke width in image px: the step's lp at the capture's scale, but
/// never more than an eighth of the image's short side, and at least 1.
pub fn cap_width(lp: f32, px_per_lp: f32, img: (u32, u32)) -> f32 {
    (lp * px_per_lp).min(img.0.min(img.1) as f32 / 8.0).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_ink_is_dark_on_light_inks_and_white_on_dark() {
        assert_eq!(on_ink(0xFF453A), 0x1C1B1A);
        assert_eq!(on_ink(0xFFD60A), 0x1C1B1A);
        assert_eq!(on_ink(0x0A84FF), 0x1C1B1A);
        assert_eq!(on_ink(0x000000), 0xFFFFFF);
    }

    #[test]
    fn widths_cap_at_an_eighth_of_a_tiny_image() {
        assert_eq!(cap_width(4.0, 3.0, (1080, 2400)), 12.0);
        assert_eq!(cap_width(32.0, 3.0, (120, 60)), 7.5);
        assert_eq!(cap_width(2.0, 0.1, (120, 60)), 1.0);
    }
}
