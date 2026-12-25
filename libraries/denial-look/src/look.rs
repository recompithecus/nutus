//! The look an app takes from Denial's settings.

use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;

use crate::accent;
use crate::chosen::{Chosen, last_loaded};
use crate::files::{settings, wallpaper_accent, wallpaper_accent_path};
use crate::fonts::ThemeFont;
use crate::icons::IconFamily;
use crate::live;
use crate::theme::{Ink, Input, Surfaces, Theme};
use crate::{
    Appearance, DEFAULT_ACCENT, GLASS_OPACITY, INTERFACE_ROUNDNESS, MIN_WINDOW_ALPHA, Spring,
    SpringParams, Tween, WINDOW_ROUNDNESS, palette, words,
};

pub struct Look {
    /// Every value the look is built from; `palette` is its colours in the
    /// appearance the user chose.
    pub theme: &'static Theme,
    /// The fonts the theme's package brings, for the app's text system
    /// (`denial_look_gpui::ui_font`).
    pub theme_fonts: Vec<ThemeFont>,
    /// The icons it brings, which `denial_look_gpui::ui_font` puts in use.
    pub theme_icons: Option<Arc<IconFamily>>,
    /// What the theme makes surfaces of, whatever the user's transparency
    /// setting is; none leaves it to the setting.
    pub surfaces: Option<Surfaces>,
    /// The accent the theme suggests, 0xRRGGBB: the accent only while
    /// `appearance.accentSource` is `theme`.
    pub suggested_accent: Option<u32>,
    pub appearance: Appearance,
    pub palette: palette::Palette,
    pub accent: u32,
    /// The colour the user chose, before the theme moved it to read.
    pub chosen_accent: u32,
    /// Text and icons on an accent fill.
    pub on_accent: u32,
    /// The accent for text on opaque surfaces: readable against canvas.
    pub accent_text: u32,
    /// Alpha of the glass tint behind the whole window. At 1.0 the window is
    /// opaque canvas; below it Denial frosts the desktop behind the window.
    pub window_alpha: f32,
    /// The user's app-panel opacity, before the group and chip floors.
    pub panel_alpha: f32,
    /// The corners of windows: the window roundness.
    pub window_radius: f32,
    /// What everything inside a window is rounded from: the interface
    /// roundness.
    pub interface_radius: f32,
    /// Denial's animation duration scale; zero means reduced motion.
    pub duration_scale: f32,
    /// Denial's vibration strength in percent (0..=200); zero when vibration
    /// is turned off (`sound.vibration` / `sound.vibrationStrength`).
    pub vibration_strength: u8,
    /// The user's font family, if they chose one.
    pub font: Option<String>,
}

impl Look {
    pub fn load() -> Self {
        let settings = settings();
        words::follow(&settings);
        let wallpaper = wallpaper_accent_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| wallpaper_accent(&bytes));
        let look = Self::from_settings_and_wallpaper(&settings, wallpaper);
        live::set_first_theme(look.theme);
        *last_loaded() = Some(Chosen {
            theme: look.theme,
            fonts: look.theme_fonts.clone(),
            icons: look.theme_icons.clone(),
            surfaces: look.surfaces,
            accent: look.suggested_accent,
        });
        look
    }

    pub fn from_settings(settings: &Value) -> Self {
        Self::from_settings_and_wallpaper(settings, None)
    }

    /// The look `settings` give, with the accent Denial took from the
    /// wallpaper when they ask for that one.
    pub fn from_settings_and_wallpaper(settings: &Value, wallpaper: Option<u32>) -> Self {
        let appearance = &settings["appearance"];
        let number = |value: &Value, default: f32| {
            value
                .as_f64()
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let Chosen {
            theme,
            fonts: theme_fonts,
            icons: theme_icons,
            surfaces,
            accent: suggested_accent,
        } = Chosen::of(appearance["theme"].as_str());
        // noPreference keeps Denial's dark fallback, as the shell does.
        let (scheme, palette) = match appearance["colorSchemePreference"].as_str() {
            Some("preferLight") => (Appearance::Light, theme.light),
            _ => (Appearance::Dark, theme.dark),
        };
        let custom = appearance["customAccentColor"].as_u64();
        let custom = custom.map(|argb| (argb & 0xFF_FFFF) as u32);
        let kept = match appearance["accentSource"].as_str() {
            // With nothing suggested, the theme's is the user's own.
            Some("theme") => suggested_accent.or(custom),
            Some("custom") => custom,
            _ => None,
        };
        let accent = match kept {
            Some(accent) => accent,
            None => wallpaper.unwrap_or(DEFAULT_ACCENT),
        };
        let glass = &appearance["glass"];
        // As the shell reads the glass: a missing control takes the older
        // shared opacity.
        let glass_number =
            |key: &str, default: f32| number(&glass[key], number(&glass["opacity"], default));
        let mode = match surfaces {
            Some(Surfaces::Opaque) => Some("off"),
            Some(Surfaces::Glass) => Some("glass"),
            None => appearance["transparencyMode"].as_str(),
        };
        let (window_alpha, panel_alpha) = match mode {
            // Match ShellAppearanceSettings, which defaults to glass when omitted.
            Some("glass") | None => (
                glass_number("windowOpacity", GLASS_OPACITY),
                glass_number("appPanelOpacity", GLASS_OPACITY),
            ),
            // Blur keeps the glass's window opacity, the one key for the
            // backing behind apps.
            Some("blur") => (
                glass_number("windowOpacity", MIN_WINDOW_ALPHA),
                number(&appearance["panelOpacity"], 0.5).clamp(0.05, 1.0),
            ),
            _ => (1.0, 1.0),
        };
        let window_roundness = number(&appearance["windowCornerRadiusScale"], WINDOW_ROUNDNESS);
        let interface_roundness = number(
            &appearance["interfaceCornerRadiusScale"],
            INTERFACE_ROUNDNESS,
        );
        let font = appearance["fontFamily"]
            .as_str()
            .filter(|family| !family.is_empty())
            .map(str::to_owned);
        let sound = &settings["sound"];
        let vibration_strength = if sound["vibration"].as_bool() == Some(false) {
            0
        } else {
            (number(&sound["vibrationStrength"], 1.0).clamp(0.0, 2.0) * 100.0).round() as u8
        };
        let chosen_accent = accent;
        let accent = accent::derive(theme.accent, accent, scheme, &palette);
        let base = theme.radii.base;
        Self {
            theme,
            theme_fonts,
            theme_icons,
            surfaces,
            suggested_accent,
            appearance: scheme,
            palette,
            accent: accent.fill,
            chosen_accent,
            on_accent: accent.on_fill,
            accent_text: accent.text,
            window_alpha: window_alpha.clamp(MIN_WINDOW_ALPHA, 1.0),
            panel_alpha: panel_alpha.clamp(0.0, 1.0),
            window_radius: base * window_roundness.max(0.0),
            interface_radius: base * interface_roundness.max(0.0),
            duration_scale: number(&settings["animations"]["durationScale"], 1.0).clamp(0.0, 4.0),
            vibration_strength,
            font,
        }
    }

    /// Takes `chosen` as the accent, with its companions as the theme
    /// finds them: for a picker that shows a colour before it is kept.
    pub fn set_accent(&mut self, chosen: u32) {
        let accent = accent::derive(self.theme.accent, chosen, self.appearance, &self.palette);
        self.chosen_accent = chosen;
        self.accent = accent.fill;
        self.on_accent = accent.on_fill;
        self.accent_text = accent.text;
    }

    /// The size of text that Denial's own look draws at `own`: the theme's
    /// role for it. Text larger than a heading is its app's own, as a clock's
    /// time is.
    pub fn text_size(&self, own: f32) -> f32 {
        self.theme.text_size(own)
    }

    /// The weight of text that Denial's own look draws at `own`: a theme with
    /// roles has one for the names you act on and one for the rest.
    pub fn text_weight(&self, own: f32) -> f32 {
        let weights = &self.theme.weights;
        match (self.theme.parts.roles, own) {
            (false, _) => own,
            (true, 500.0..) => weights.medium,
            (true, _) => weights.regular,
        }
    }

    /// The colour of `ink`.
    pub fn ink(&self, ink: Ink) -> u32 {
        match ink {
            Ink::Accent => self.accent_text,
            Ink::Foreground => self.palette.foreground,
            Ink::Secondary => self.palette.secondary,
            Ink::Tertiary => self.palette.tertiary,
        }
    }

    /// Radius of a floating group or island placed `INSET` from the window
    /// edge, laid out for what the session is used with.
    pub fn group_radius(&self) -> f32 {
        self.group_radius_for(live::session_input())
    }

    /// Radius of a group laid out for `input`.
    pub fn group_radius_for(&self, input: Input) -> f32 {
        let radii = &self.theme.radii;
        let touch = self
            .nested(self.interface_radius, radii.group_inset)
            .max(self.interface_radius * radii.group_share);
        match input {
            Input::Touch => touch,
            Input::Pointer => (touch * radii.pointer_share).max(radii.min),
        }
    }

    /// The corner of a shape set `inset` into a container with corner
    /// `container`: it follows the container's, and keeps the theme's share
    /// of it where the inset would take it all.
    pub fn nested(&self, container: f32, inset: f32) -> f32 {
        self.theme.radii.nested(container, inset)
    }

    /// Radius of message bubbles and of the conversation islands shaped like
    /// them. The last bubble of a run turns its corner toward the sender down
    /// to `MIN_RADIUS`.
    pub fn bubble_radius(&self) -> f32 {
        self.interface_radius.max(self.theme.radii.min)
    }

    /// The window backing: the glass tint at window opacity, never below
    /// the ground floor, or opaque canvas at 1.0. Color and alpha.
    pub fn backing(&self) -> (u32, f32) {
        if self.window_alpha >= 1.0 {
            (self.palette.canvas, 1.0)
        } else {
            (
                self.palette.glass,
                self.window_alpha.max(self.palette.ground_floor),
            )
        }
    }

    /// Tint alpha of a glass group: app-panel opacity, never below the
    /// group floor.
    pub fn group_alpha(&self) -> f32 {
        self.panel_alpha.max(self.palette.group_floor)
    }

    /// An island's fill, color and alpha: a lit pane where the palette lifts
    /// islands (the dark appearance), otherwise the glass tint at app-panel
    /// opacity, deep enough that window and island together reach the island
    /// floor; opaque raised in an opaque window.
    pub fn island_fill(&self) -> (u32, f32) {
        if self.window_alpha >= 1.0 {
            return (self.palette.raised, 1.0);
        }
        if self.palette.pane_lift > 0.0 {
            return (self.palette.foreground, self.palette.pane_lift);
        }
        let floor = 1.0 - (1.0 - self.palette.island_floor) / (1.0 - self.window_alpha);
        (
            self.palette.glass,
            self.panel_alpha.max(floor).clamp(0.0, 1.0),
        )
    }

    /// Tint alpha of a chip: app-panel opacity, never below the chip floor.
    pub fn chip_alpha(&self) -> f32 {
        self.panel_alpha.max(self.palette.chip_floor)
    }

    pub fn tween(&self, millis: u64) -> Tween {
        self.tween_at(Instant::now(), 0, millis)
    }

    /// A tween that starts `delay` milliseconds after `start`, as item i of
    /// a stagger does.
    pub(crate) fn tween_at(&self, start: Instant, delay: u64, millis: u64) -> Tween {
        Tween {
            start,
            scale: self.duration_scale,
            delay: delay as f32,
            millis: millis as f32,
        }
    }

    /// A spring at rest at `value`, on Denial's duration scale.
    pub fn spring(&self, params: SpringParams, value: f32) -> Spring {
        Spring::new(params, value, self.duration_scale)
    }

    pub fn reduced_motion(&self) -> bool {
        self.duration_scale == 0.0
    }

    /// The user's font if installed, otherwise the first installed fallback.
    pub fn font_family(&self, installed: &[String]) -> String {
        self.font
            .iter()
            .map(String::as_str)
            .chain(self.theme.fonts.iter().copied())
            .find(|family| installed.iter().any(|name| name == family))
            .unwrap_or("DejaVu Sans")
            .to_owned()
    }
}

pub(crate) const FALLBACK_FONTS: [&str; 5] = [
    "Noto Sans",
    "Adwaita Sans",
    "Inter",
    "Cantarell",
    "DejaVu Sans",
];
