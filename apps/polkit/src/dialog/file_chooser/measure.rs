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

/// `name` cut in its middle with "…" to fit `room`, keeping its start and
/// its end (the extension and the part names differ by); as it is when it
/// fits. `measure` gives a string's width.
pub fn middle(name: &str, room: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(name) <= room {
        return name.to_owned();
    }
    let chars: Vec<char> = name.chars().collect();
    // The end keeps the extension and a little before it.
    let (mut keep_start, mut keep_end) = (chars.len() / 2, chars.len() - chars.len() / 2);
    loop {
        let candidate: String = chars[..keep_start]
            .iter()
            .chain(std::iter::once(&'\u{2026}'))
            .chain(chars[chars.len() - keep_end..].iter())
            .collect();
        if measure(&candidate) <= room || keep_start + keep_end <= 2 {
            return candidate;
        }
        // Take from the longer side, the start first when even.
        if keep_start >= keep_end {
            keep_start -= 1;
        } else {
            keep_end -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character one unit wide.
    fn count(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn a_long_name_is_cut_in_its_middle() {
        let name = "artcraft-launcher-0.21.0-linux-aarch64.AppImage";
        assert_eq!(middle(name, 100.0, count), name);
        let cut = middle(name, 30.0, count);
        assert_eq!(count(&cut), 30.0);
        assert!(cut.starts_with("artcraft-laun"));
        assert!(cut.ends_with("ch64.AppImage"));
        assert!(cut.contains('\u{2026}'));
        // Never less than a character each side of the cut.
        assert_eq!(count(&middle("abcdef", 0.0, count)), 3.0);
    }
}
