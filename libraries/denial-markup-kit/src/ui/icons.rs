//! Markup's icons: Denial's own where it has them (Close, Copy, Delete,
//! Share, More, Read as ✓, Alert, New as the pen), the rest drawn in the
//! same hand: 24-unit outlines, stroke 2, round caps and joins. Served
//! beside `denial_look_gpui::Assets` under `markup/`.

use std::borrow::Cow;

use denial_look_gpui::{Assets, Icon};
use gpui::{AssetSource, Result, SharedString, Svg, prelude::*, svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Shared(Icon),
    Marker,
    Arrow,
    Box,
    BoxFilled,
    Text,
    Redact,
    Crop,
    Undo,
    Redo,
    ChevronDown,
    Label,
    Plain,
    Size,
    Tune,
    Free,
    Blur,
    /// The picture's own shape, for the crop's Original.
    Original,
    /// A square, for the crop's Square.
    Square,
    Play,
    Pause,
    Sound,
    SoundOff,
    Timeline,
    /// When a mark shows: the whole clip, a part, from here, until here.
    ShowsWhole,
    ShowsPart,
    ShowsFrom,
    ShowsUntil,
    /// Lines of text under a lens: Find private info.
    FindText,
    /// A shield with an alert: private details found.
    ShieldAlert,
    /// An eye struck through: share or hide them hidden.
    EyeOff,
}

impl Glyph {
    fn name(self) -> &'static str {
        match self {
            Glyph::Shared(_) => "",
            Glyph::Marker => "marker",
            Glyph::Arrow => "arrow",
            Glyph::Box => "box",
            Glyph::BoxFilled => "box-filled",
            Glyph::Text => "text",
            Glyph::Redact => "redact",
            Glyph::Crop => "crop",
            Glyph::Undo => "undo",
            Glyph::Redo => "redo",
            Glyph::ChevronDown => "chevron-down",
            Glyph::Label => "label",
            Glyph::Plain => "plain",
            Glyph::Size => "size",
            Glyph::Tune => "tune",
            Glyph::Free => "free",
            Glyph::Blur => "blur",
            Glyph::Original => "original",
            Glyph::Square => "square",
            Glyph::Play => "play",
            Glyph::Pause => "pause",
            Glyph::Sound => "sound",
            Glyph::SoundOff => "sound-off",
            Glyph::Timeline => "timeline",
            Glyph::ShowsWhole => "shows-whole",
            Glyph::ShowsPart => "shows-part",
            Glyph::ShowsFrom => "shows-from",
            Glyph::ShowsUntil => "shows-until",
            Glyph::FindText => "find-text",
            Glyph::ShieldAlert => "shield-alert",
            Glyph::EyeOff => "eye-off",
        }
    }

    /// GPUI paints an svg in one colour from its alpha, so fills are black.
    fn shapes(self) -> &'static str {
        match self {
            Glyph::Shared(_) => "",
            Glyph::Marker => r#"<path d="M14.5 3.5l6 6-7.5 7.5H9.5V13.5z"/><path d="M9.5 17L7 19.5H3.5"/><path d="M12 6l6 6"/>"#,
            Glyph::Arrow => r#"<path d="M5 19L19 5M10 5h9v9"/>"#,
            Glyph::Box => r#"<rect x="4" y="5" width="16" height="14" rx="1.5"/>"#,
            Glyph::BoxFilled => r#"<rect x="4" y="5" width="16" height="14" rx="1.5" fill="black"/>"#,
            Glyph::Text => r#"<path d="M5 7V4.5h14V7M12 4.5v15M9 19.5h6"/>"#,
            Glyph::Redact => {
                r#"<rect x="4" y="4" width="16" height="16" rx="2"/><path fill="black" stroke="none" d="M4 9.3h5.3v5.4H4zM9.3 4h5.4v5.3H9.3zM14.7 9.3H20v5.4h-5.3zM9.3 14.7h5.4V20H9.3z"/>"#
            }
            Glyph::Crop => r#"<path d="M6.5 2.5v15h15M2.5 6.5h15v15"/>"#,
            Glyph::Undo => r#"<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 010 11H11"/>"#,
            Glyph::Redo => r#"<path d="M15 14l5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 000 11H13"/>"#,
            Glyph::ChevronDown => r#"<path d="M7 10l5 5 5-5"/>"#,
            // The label's letter is cut out of its fill.
            Glyph::Label => {
                r#"<path fill="black" stroke="none" fill-rule="evenodd" d="M6 6h12a3 3 0 013 3v6a3 3 0 01-3 3H6a3 3 0 01-3-3V9a3 3 0 013-3zM12 8.6l-3.6 7.2h1.9l.6-1.3h2.2l.6 1.3h1.9zM12 11.6l.5 1.2h-1z"/>"#
            }
            Glyph::Plain => r#"<path d="M7 18l5-12 5 12M8.8 14h6.4"/>"#,
            Glyph::Size => r#"<path d="M2.5 19L8 5l5.5 14M4.5 14.5h7M15 19l3-7.5 3 7.5M16.2 16.5h3.6"/>"#,
            Glyph::Tune => r#"<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>"#,
            Glyph::Free => r#"<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>"#,
            Glyph::Blur => {
                r#"<circle cx="12" cy="12" r="3" fill="black" stroke="none"/><circle cx="12" cy="12" r="6" stroke-opacity=".55"/><circle cx="12" cy="12" r="9" stroke-opacity=".25"/>"#
            }
            Glyph::Original => r#"<rect x="3" y="6" width="18" height="12" rx="1.5"/>"#,
            Glyph::Square => r#"<rect x="5" y="5" width="14" height="14" rx="1.5"/>"#,
            Glyph::Play => r#"<path d="M8 5.5v13l10.5-6.5z" fill="black"/>"#,
            Glyph::Pause => r#"<path d="M8.5 6v12M15.5 6v12" stroke-width="3"/>"#,
            Glyph::Sound => r#"<path d="M4 10v4h3.5l4.5 4V6l-4.5 4z"/><path d="M15.5 9a4 4 0 010 6M18 6.5a7.5 7.5 0 010 11"/>"#,
            Glyph::SoundOff => r#"<path d="M4 10v4h3.5l4.5 4V6l-4.5 4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>"#,
            Glyph::Timeline => r#"<path d="M3 8v8M21 8v8M3 12h18"/><path d="M10 6v12" stroke-width="2.5"/>"#,
            Glyph::ShowsWhole => r#"<path d="M4 7v10M20 7v10M4 12h16"/>"#,
            Glyph::ShowsPart => r#"<path d="M4 7v10M20 7v10" stroke-opacity=".4"/><path d="M9 8v8M15 8v8M9 12h6"/>"#,
            Glyph::ShowsFrom => r#"<path d="M6 6v12M6 12h13M15 8l4 4-4 4"/>"#,
            Glyph::ShowsUntil => r#"<path d="M18 6v12M5 12h13M9 8l-4 4 4 4"/>"#,
            Glyph::FindText => r#"<path d="M3.5 6h10M3.5 10.5h6M3.5 15h4"/><circle cx="15" cy="14" r="4"/><path d="M18 17l3 3"/>"#,
            Glyph::ShieldAlert => {
                r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M12 8v4"/><path d="M12 16h.01"/>"#
            }
            Glyph::EyeOff => {
                r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>"#
            }
        }
    }
}

const OWN: [Glyph; 30] = [
    Glyph::Marker,
    Glyph::Arrow,
    Glyph::Box,
    Glyph::BoxFilled,
    Glyph::Text,
    Glyph::Redact,
    Glyph::Crop,
    Glyph::Undo,
    Glyph::Redo,
    Glyph::ChevronDown,
    Glyph::Label,
    Glyph::Plain,
    Glyph::Size,
    Glyph::Tune,
    Glyph::Free,
    Glyph::Blur,
    Glyph::Original,
    Glyph::Square,
    Glyph::Play,
    Glyph::Pause,
    Glyph::Sound,
    Glyph::SoundOff,
    Glyph::Timeline,
    Glyph::ShowsWhole,
    Glyph::ShowsPart,
    Glyph::ShowsFrom,
    Glyph::ShowsUntil,
    Glyph::FindText,
    Glyph::ShieldAlert,
    Glyph::EyeOff,
];

/// `glyph`, `size` u square, in `color`.
pub fn glyph(glyph: Glyph, size: f32, color: gpui::Hsla) -> Svg {
    match glyph {
        Glyph::Shared(icon) => denial_look_gpui::icon(icon, gpui::px(size), color),
        own => svg().path(format!("markup/{}.svg", own.name())).flex_none().size(gpui::px(size)).text_color(color),
    }
}

/// Denial's icons and Markup's own.
pub struct MarkupAssets;

impl AssetSource for MarkupAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path.strip_prefix("markup/").and_then(|file| file.strip_suffix(".svg")) else {
            return Assets.load(path);
        };
        Ok(OWN.iter().find(|glyph| glyph.name() == name).map(|glyph| {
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
        let mut list = Assets.list(path)?;
        list.extend(
            OWN.iter()
                .map(|glyph| SharedString::from(format!("markup/{}.svg", glyph.name())))
                .filter(|glyph_path| glyph_path.starts_with(path)),
        );
        Ok(list)
    }
}
