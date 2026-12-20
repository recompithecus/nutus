//! How wide a line of text is, shaped in the picker's font: for a panel's
//! width, the crumbs that fit and a name cut in its middle. Called when what
//! is shown changes, never for every frame.

use gpui::{Font, FontWeight, SharedString, TextRun, Window, px};

/// The width of `text` at `size` and `weight`, in the window's units.
pub fn width(window: &Window, font: &Font, weight: FontWeight, size: f32, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let font = Font {
        weight,
        ..font.clone()
    };
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size),
        &[run],
        None,
    );
    f32::from(line.width)
}
