//! The picker's own glyphs, beside the apps' shared set: files, folders,
//! places and the strip's tools, drawn as the shared icons are (24-unit
//! outlines, stroke 2, round ends). The dialogs' asset source serves both.

use std::borrow::Cow;

use denial_look_gpui::Icon;
use gpui::{AssetSource, Hsla, Pixels, Result, SharedString, Svg, prelude::*, svg};

/// Where the picker's glyphs are served, beside the shared `icons/`.
const PREFIX: &str = "file-chooser/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Folder,
    Image,
    File,
    Document,
    Film,
    Video,
    Download,
    Home,
    Music,
    Sort,
    Sliders,
    Play,
    Terminal,
    Usb,
}

const ALL: [Glyph; 14] = [
    Glyph::Folder,
    Glyph::Image,
    Glyph::File,
    Glyph::Document,
    Glyph::Film,
    Glyph::Video,
    Glyph::Download,
    Glyph::Home,
    Glyph::Music,
    Glyph::Sort,
    Glyph::Sliders,
    Glyph::Play,
    Glyph::Terminal,
    Glyph::Usb,
];

impl Glyph {
    fn name(self) -> &'static str {
        match self {
            Glyph::Folder => "folder",
            Glyph::Image => "image",
            Glyph::File => "file",
            Glyph::Document => "document",
            Glyph::Film => "film",
            Glyph::Video => "video",
            Glyph::Download => "download",
            Glyph::Home => "home",
            Glyph::Music => "music",
            Glyph::Sort => "sort",
            Glyph::Sliders => "sliders",
            Glyph::Play => "play",
            Glyph::Terminal => "terminal",
            Glyph::Usb => "usb",
        }
    }

    /// The shapes inside the 24-unit square.
    fn shapes(self) -> &'static str {
        match self {
            Glyph::Folder => {
                r#"<path d="M3.5 7a1.5 1.5 0 011.5-1.5h4.3l2 2.2H19a1.5 1.5 0 011.5 1.5v8.8a1.5 1.5 0 01-1.5 1.5H5a1.5 1.5 0 01-1.5-1.5z"/>"#
            }
            Glyph::Image => {
                r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><circle cx="9" cy="10" r="1.5"/><path d="M20.5 15.5l-5-5-9 9"/>"#
            }
            Glyph::File => r#"<path d="M6 3.5h7.5L18 8v12.5H6z"/><path d="M13.5 3.5V8H18"/>"#,
            Glyph::Document => {
                r#"<path d="M6 3.5h7.5L18 8v12.5H6z"/><path d="M13.5 3.5V8H18M9 12.5h6M9 16h6"/>"#
            }
            Glyph::Film => {
                r#"<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M8 4v16M16 4v16M4 9h4M4 15h4M16 9h4M16 15h4"/>"#
            }
            Glyph::Video => {
                r#"<rect x="3" y="6.5" width="12.5" height="11" rx="2"/><path d="M15.5 10.5l5-3v9l-5-3"/>"#
            }
            Glyph::Download => r#"<path d="M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19.5h14"/>"#,
            Glyph::Home => {
                r#"<path d="M4 10.5L12 4l8 6.5V19a1 1 0 01-1 1h-4.5v-5.5h-5V20H5a1 1 0 01-1-1z"/>"#
            }
            Glyph::Music => {
                r#"<path d="M9 17.5V5.5l10-2v12"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>"#
            }
            Glyph::Sort => {
                r#"<path d="M7 19.5v-15M3.5 8L7 4.5 10.5 8M17 4.5v15M13.5 16l3.5 3.5 3.5-3.5"/>"#
            }
            Glyph::Sliders => {
                r#"<path d="M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4"/>"#
            }
            Glyph::Play => r#"<path d="M8 5.5v13l10.5-6.5z"/>"#,
            Glyph::Terminal => r#"<path d="M5 7l5 5-5 5M12.5 18H19"/>"#,
            Glyph::Usb => {
                r#"<circle cx="10" cy="7" r="1"/><circle cx="4" cy="20" r="1"/><path d="M4.7 19.3L19 5M21 3l-3 1 2 2zM9.26 7.68L5 12l2 5M10 14l5 2 3.5-3.5M18 12l1-1 1 1-1 1z"/>"#
            }
        }
    }

    fn path(self) -> String {
        format!("{PREFIX}{}.svg", self.name())
    }
}

/// A mark the picker draws: one of the shared icons or one of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Icon(Icon),
    Glyph(Glyph),
}

impl Mark {
    /// The mark, `size` square, in `color`.
    pub fn draw(self, size: Pixels, color: Hsla) -> Svg {
        match self {
            Mark::Icon(icon) => denial_look_gpui::icon(icon, size, color),
            Mark::Glyph(glyph) => svg()
                .path(glyph.path())
                .flex_none()
                .size(size)
                .text_color(color),
        }
    }
}

/// The dialogs' assets: the shared icons, and the picker's glyphs under
/// `file-chooser/`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path
            .strip_prefix(PREFIX)
            .and_then(|file| file.strip_suffix(".svg"))
        else {
            return denial_look_gpui::Assets.load(path);
        };
        Ok(ALL.iter().find(|glyph| glyph.name() == name).map(|glyph| {
            Cow::Owned(
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                    glyph.shapes()
                )
                .into_bytes(),
            )
        }))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut listed = denial_look_gpui::Assets.list(path)?;
        listed.extend(
            ALL.iter()
                .map(|glyph| SharedString::from(glyph.path()))
                .filter(|glyph_path| glyph_path.starts_with(path)),
        );
        Ok(listed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_and_shared_icon_is_served() {
        for glyph in ALL {
            let svg = Assets.load(&glyph.path()).unwrap().unwrap();
            assert!(std::str::from_utf8(&svg).unwrap().contains(glyph.shapes()));
        }
        assert!(Assets.load("icons/close.svg").unwrap().is_some());
        assert!(Assets.load("file-chooser/nothing.svg").unwrap().is_none());
        assert_eq!(Assets.list(PREFIX).unwrap().len(), ALL.len());
    }
}
