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
