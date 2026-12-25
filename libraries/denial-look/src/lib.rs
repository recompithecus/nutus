//! Denial's application look for native Rust clients.
//!
//! Tokens follow Denial's docs/MOBILE_APP_MATERIALS.md, on phones and in
//! wide windows alike: the window frost, islands, glass groups and chips.
//! The user's appearance, accent, opacity,
//! roundness and motion come from the settings the running Denial session
//! publishes in $XDG_RUNTIME_DIR/denial/settings.json, the accent taken from
//! the wallpaper from Denial's ~/.local/state/denial/accent-color-v1, and
//! `SettingsWatch` follows both, and the file of the chosen theme.
//! The language the apps' words are in comes from there too (`words`).
//!
//! Every value comes from a [`Theme`]: Denial's own look ([`theme::DENIAL`])
//! unless `appearance.theme` names another, a file in the data folders
//! ([`theme_file`]) or one the build has ([`contributed`]). The constants below are Denial's
//! own values; an app takes them from the theme: the shared lengths from
//! [`gutter`] and its neighbours, which follow the theme while it is open.

mod accent;
mod apart;
mod bounds;
mod chosen;
mod color;
pub mod contributed;
mod easing;
mod alone;
mod files;
mod icon_file;
mod icon_ink;
pub mod icons;
pub mod floating;
mod fonts;
mod installed;
mod live;
mod look;
mod marks;
pub mod mobile;
pub mod motion;
pub mod palette;
pub mod spring;
mod stamp;
pub mod theme;
pub mod theme_file;
pub mod themes;
mod watch;
pub mod words;

pub use accent::{Accent, from_hsl, to_hsl};
pub use alone::{alone, run_alone};
pub use bounds::{theme_at_every_length, themes_of_every_length};
pub use color::{APART, FAINT_PRESS, FAINT_READS, HEAVIER, NEWS_TINT, READS, SELECTED, SHADE, TOLD, VEILS, inks_apart, alpha_that_reads, away_from, WARNING, warning_on, contrast, lerp, lerp_rgb, on, on_own_tint, reads_on};
pub use easing::{
    Tween, cubic_bezier, decelerate, ease_in, ease_in_cubic, ease_out_back, ease_out_cubic, stagger,
};
pub use files::settings;
pub use fonts::{ThemeFont, is_engine_name};
pub use live::{
    content_edge, group_height, gutter, island_gap, nested_radius, session_input, set_theme,
    touch_size,
};
pub use look::Look;
pub use marks::MarkColours;
pub use spring::{Spring, SpringParams, springs};
pub use theme::{Input, Metric, Theme};
pub use watch::SettingsWatch;

use files::apps_scale;

/// The two application appearances, from `appearance.colorSchemePreference`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Dark,
    Light,
}

/// How many of the screen's logical pixels one of an app's own is: Denial's
/// apps are laid out a tenth smaller than the screen's scale, and the App
/// size setting multiplies that again. They still draw at the screen's full
/// resolution. Never applied alone: [`app_zoom`] gives the whole zoom, and
/// `denial_look_gpui::zoom_app` sets it.
pub const APP_ZOOM: f32 = 0.9;

/// What an app's windows are to Denial, which decides who applies the apps
/// scale (Settings' App size).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// An ordinary window. Denial draws it at the apps scale itself.
    Window,
    /// A layer-shell surface, such as a phone's system dialog. Denial keeps
    /// it at the shell's scale, so the app applies the apps scale itself.
    Layer,
}

/// The zoom an app's windows take, so every app comes out the same size
/// at any App size: [`APP_ZOOM`], times the apps scale where Denial does
/// not apply it. `denial_look_gpui::zoom_app` sets it.
pub fn app_zoom(surface: Surface) -> f32 {
    zoom_for(surface, apps_scale())
}

fn zoom_for(surface: Surface, apps_scale: f32) -> f32 {
    match surface {
        Surface::Window => APP_ZOOM,
        Surface::Layer => APP_ZOOM * apps_scale,
    }
}

/// Distance of floating groups and islands from the window edge and from
/// each other: the gutter.
pub const INSET: f32 = 6.0;
/// Foreground at this alpha fills a control inside an island or group;
/// controls never get their own glass.
pub const CONTROL_FILL: f32 = 0.08;
/// Foreground at this alpha fills a control while it is pressed.
pub const PRESSED_FILL: f32 = 0.16;
/// Foreground at this alpha fills a row under the pointer.
pub const HOVER_FILL: f32 = 0.05;
pub const MIN_RADIUS: f32 = 3.0;
/// An island or group keeps at least this share of the interface radius, and
/// what is nested in a container this share of the container's: at low
/// roundness the gutter would otherwise take the whole radius and leave
/// squares.
const GROUP_SHARE: f32 = 0.7;
const NESTED_SHARE: f32 = 0.55;
/// The radius at roundness 1, for windows and for the interface alike.
const BASE_RADIUS: f32 = 20.0;
/// The roundness of windows and of the interface until they are set, as the
/// shell keeps them.
const WINDOW_ROUNDNESS: f32 = 0.5;
const INTERFACE_ROUNDNESS: f32 = 1.2;
/// Below this the compositor would leave soft shadows as isolated frost.
const MIN_WINDOW_ALPHA: f32 = 3.0 / 255.0;
/// The shell's glass opacity when the settings hold none.
const GLASS_OPACITY: f32 = 0.4;
const DEFAULT_ACCENT: u32 = 0xD0BCFF;
/// Accent text is shifted toward the foreground until it reaches this
/// contrast against canvas.
const ACCENT_TEXT_CONTRAST: f32 = 4.5;

#[cfg(test)]
mod easing_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_tests;
