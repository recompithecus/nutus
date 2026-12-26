//! What Settings can show (its screens) and how a screen comes and goes.

use std::time::Instant;

use gpui::SharedString;

use denial_look::{Tween, decelerate, ease_out_cubic, motion, stagger};
use denial_look_gpui::built_in_icons;

use super::STAGGERED;
use super::ai::AiScreen;
use crate::catalog::{self, Content, Page};

#[derive(Clone)]
pub(super) enum Screen {
    /// The pages, in their groups; with text in the search field, what it
    /// finds.
    Home,
    Page(&'static Page),
    /// The Wi-Fi networks the phone remembers.
    SavedNetworks,
    /// One saved network, by `wifi::Saved::id`, opened from the saved
    /// networks or from the Wi-Fi page.
    Network {
        id: SharedString,
        from_saved: bool,
    },
    /// One paired Bluetooth device, by its BlueZ object.
    Device {
        path: SharedString,
    },
    /// The wallpapers to pick from.
    Wallpapers,
    /// The installed themes to pick from.
    Themes,
    /// A phone's home or lock screen alone: its picture, to place or change.
    PlaceWallpaper {
        lock: bool,
    },
    /// The wallpapers to pick from for the monitor beside the phone.
    MonitorWallpapers,
    /// The always-on display, opened from Display or from Lock screen and
    /// security.
    AlwaysOn {
        from_lock: bool,
    },
    /// The apps to pick from for a lock screen button, or as the camera.
    Slot(app_slots::Slot),
    /// The tones to pick from for calls, messages, notifications or alarms.
    Tones(crate::tones::Kind),
    /// The fingers that unlock the phone.
    Fingers,
    /// The time zones to pick from.
    Zones,
    /// The countries the Wi-Fi rules can follow.
    Countries,
    /// The country for manual weather lookup.
    WeatherCountries,
    /// Apps currently registered for UnifiedPush notifications.
    PushApps,
    /// On-screen keyboard word suggestion languages.
    SuggestionLanguages,
    /// Keyboard XKB layout choices.
    KeyboardLayouts,
    /// One Android app, by its package.
    AndroidApp {
        package: SharedString,
    },
    /// One app that is not Android's, by its desktop entry's id.
    App {
        id: SharedString,
    },
    /// The options of one plugin, by its page's id; with `part`, the page a
    /// row on that one opens, by the row's id.
    PluginOptions {
        page: SharedString,
        part: Option<SharedString>,
    },
    /// Battery and charging: the level, the charge limit and bypass
    /// charging, opened from Power or from Battery.
    Charging {
        from_battery: bool,
    },
    /// AI providers' screens: a task, a context, a provider, Add provider.
    Ai(super::ai::AiScreen),
    /// Lock screen and security › Keyring.
    Keyring,
    /// Mobile network › Data usage: the cycle, its pace and its limits.
    DataUsage,
    /// Language and keyboard › Speech models.
    SpeechModels,
    /// One speech model, by the provider's id.
    SpeechModel {
        id: SharedString,
    },
}

impl PartialEq for Screen {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Screen::Home, Screen::Home)
            | (Screen::SavedNetworks, Screen::SavedNetworks)
            | (Screen::Wallpapers, Screen::Wallpapers)
            | (Screen::Themes, Screen::Themes)
            | (Screen::MonitorWallpapers, Screen::MonitorWallpapers)
            | (Screen::Fingers, Screen::Fingers)
            | (Screen::Zones, Screen::Zones)
            | (Screen::Countries, Screen::Countries)
            | (Screen::WeatherCountries, Screen::WeatherCountries)
            | (Screen::PushApps, Screen::PushApps)
            | (Screen::SuggestionLanguages, Screen::SuggestionLanguages)
            | (Screen::KeyboardLayouts, Screen::KeyboardLayouts)
            | (Screen::Keyring, Screen::Keyring)
            | (Screen::DataUsage, Screen::DataUsage)
            | (Screen::SpeechModels, Screen::SpeechModels)
            | (Screen::AlwaysOn { .. }, Screen::AlwaysOn { .. })
            | (Screen::Charging { .. }, Screen::Charging { .. }) => true,
            (Screen::Ai(a), Screen::Ai(b)) => a == b,
            (Screen::Page(a), Screen::Page(b)) => std::ptr::eq(*a, *b),
            (Screen::PlaceWallpaper { lock: a }, Screen::PlaceWallpaper { lock: b }) => a == b,
            (Screen::Tones(a), Screen::Tones(b)) => a == b,
            (Screen::Slot(a), Screen::Slot(b)) => a == b,
            (Screen::Network { id: a, .. }, Screen::Network { id: b, .. }) => a == b,
            (Screen::Device { path: a }, Screen::Device { path: b }) => a == b,
            (Screen::AndroidApp { package: a }, Screen::AndroidApp { package: b }) => a == b,
            (Screen::App { id: a }, Screen::App { id: b }) => a == b,
            (
                Screen::PluginOptions { page: a, part: c },
                Screen::PluginOptions { page: b, part: d },
            ) => a == b && c == d,
            (Screen::SpeechModel { id: a }, Screen::SpeechModel { id: b }) => a == b,
            _ => false,
        }
    }
}

impl Screen {
    /// The name its scroll position is kept under.
    pub(super) fn key(&self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Page(page) => page.id,
            Screen::SavedNetworks => "saved-networks",
            Screen::Network { .. } => "network",
            Screen::Device { .. } => "device",
            Screen::Wallpapers => "wallpapers",
            Screen::Themes => "themes",
            Screen::PlaceWallpaper { lock: false } => "wallpaper-home",
            Screen::PlaceWallpaper { lock: true } => "wallpaper-lock",
            Screen::MonitorWallpapers => "monitor-wallpapers",
            Screen::AlwaysOn { .. } => "always-on",
            Screen::Slot(slot) => slot.key(),
            Screen::Tones(kind) => kind.key(),
            Screen::Fingers => "fingers",
            Screen::Zones => "zones",
            Screen::Countries => "countries",
            Screen::WeatherCountries => "weather-countries",
            Screen::PushApps => "push-apps",
            Screen::SuggestionLanguages => "suggestion-languages",
            Screen::KeyboardLayouts => "keyboard-layouts",
            Screen::AndroidApp { .. } => "android-app",
            Screen::App { .. } => "app",
            Screen::PluginOptions { part: None, .. } => "plugin-options",
            Screen::PluginOptions { .. } => "plugin-options-part",
            Screen::Charging { .. } => "charging",
            Screen::Ai(ai) => ai.key(),
            Screen::Keyring => "keyring",
            Screen::DataUsage => "data-usage",
            Screen::SpeechModels => "speech-models",
            Screen::SpeechModel { .. } => "speech-model",
        }
    }

    /// The page with id `id`, or a screen other programs open as a page:
    /// `charging`, `android-app:<package>`, or `app:<desktop id>` (an
    /// Android app's id opens its Android screen).
    pub(super) fn named(id: &str) -> Option<Self> {
        if let Some(package) = id.strip_prefix("android-app:") {
            let valid = !package.is_empty()
                && package
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
            return valid.then(|| Screen::AndroidApp {
                package: package.to_owned().into(),
            });
        }
        if let Some(app) = id.strip_prefix("app:") {
            if !app.ends_with(".desktop") || app.contains('/') {
                return None;
            }
            return Some(match crate::apps::find(app).and_then(|found| found.android) {
                Some(android) => Screen::AndroidApp {
                    package: android.package.into(),
                },
                None => Screen::App {
                    id: app.to_owned().into(),
                },
            });
        }
        match id {
            "charging" => Some(Screen::Charging {
                from_battery: false,
            }),
            "theme" => Some(Screen::Themes),
            "keyring" => Some(Screen::Keyring),
            "data-usage" => Some(Screen::DataUsage),
            "speech-models" => Some(Screen::SpeechModels),
            _ => super::ai::AiScreen::named(id)
                .map(Screen::Ai)
                .or_else(|| catalog::page(id).map(Screen::Page)),
        }
    }

    /// Whether this is the page with id `id`.
    pub(super) fn is_page(&self, id: &str) -> bool {
        matches!(self, Screen::Page(page) if page.id == id)
    }

    /// Whether the phone's lock is set here, the keyring opened, a key typed,
    /// or what an app may do said: no icon on it comes from a theme's files.
    pub(super) fn guards(&self) -> bool {
        const PAGES: [&str; 4] = ["security", "permissions", "remote-control", "location"];
        let secret = matches!(
            self,
            Screen::Fingers | Screen::Keyring | Screen::Ai(AiScreen::Add | AiScreen::Provider(_))
        );
        secret || PAGES.iter().any(|page| self.is_page(page))
    }

    /// What `build` gives for this screen.
    pub(super) fn draw<T>(&self, build: impl FnOnce() -> T) -> T {
        match self.guards() {
            true => built_in_icons(build),
            false => build(),
        }
    }

    /// Wi-Fi shows networks in range here, so it keeps looking for them.
    pub(super) fn scans(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Wifi))
            || matches!(self, Screen::SavedNetworks | Screen::Network { .. })
    }

    /// The Display page shows the panel's brightness and refresh rate.
    pub(super) fn shows_panel(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Display))
    }

    pub(super) fn shows_mobile(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Mobile))
    }

    fn shows_wallpapers(&self) -> bool {
        matches!(
            self,
            Screen::Wallpapers | Screen::PlaceWallpaper { .. } | Screen::MonitorWallpapers
        )
    }

    /// Bluetooth shows devices nearby here, so it keeps looking for them.
    pub(super) fn looks(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Bluetooth))
            || matches!(self, Screen::Device { .. })
    }
}

/// Which of the screens drawn at once: the one shown, or the one leaving
/// during a switch, which takes no input.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Layer {
    Shown,
    Leaving,
}

impl Layer {
    pub(super) fn live(self) -> bool {
        self == Layer::Shown
    }
}

/// Where an island is drawn while its screen comes or goes: faded and moved
/// down by `offset` lp.
#[derive(Clone, Copy)]
pub(super) struct Motion {
    pub(super) opacity: f32,
    pub(super) offset: f32,
}

/// How far the screen pushed aside moves left, in screen widths, as the
/// new one slides over it.
pub(super) const PARALLAX: f32 = 0.3;

/// How the shown screen came in: at launch, its islands rising one after
/// another; opened from another screen, sliding in from the right over it
/// as it moves left and fades; or back from one, which slides away to the
/// right.
pub(super) struct Arrival {
    pub(super) clock: Tween,
    pub(super) launch: bool,
    pub(super) back: bool,
    pub(super) leaving: Option<Screen>,
}

impl Arrival {
    /// Island `index`, counted from the top: only launch moves islands one
    /// by one; a push moves the whole screen.
    pub(super) fn item(&self, index: usize, now: Instant) -> Motion {
        if !self.launch {
            return Motion {
                opacity: 1.0,
                offset: 0.0,
            };
        }
        let delay = stagger(
            motion::LAUNCH_DELAY,
            motion::LAUNCH_STEP,
            index.min(STAGGERED),
        );
        let t = ease_out_cubic(self.clock.segment(delay, motion::LAUNCH).progress(now));
        Motion {
            opacity: t,
            offset: motion::LAUNCH_RISE * (1.0 - t),
        }
    }

    /// The contents of the top group, which fade in at launch.
    pub(super) fn group(&self, now: Instant) -> f32 {
        if self.launch {
            self.clock.segment(0, motion::GROUP_FADE).progress(now)
        } else {
            1.0
        }
    }

    /// How far the push has come, 0 to 1, while the leaving screen shows.
    pub(super) fn gone(&self, now: Instant) -> Option<f32> {
        let push = self.clock.segment(0, motion::SLIDE);
        (self.leaving.is_some() && push.running(now)).then(|| decelerate(push.progress(now)))
    }

    /// Where a screen, and its top group's contents, are during a push:
    /// moved right by so many widths, and faded.
    pub(super) fn shift(&self, layer: Layer, now: Instant) -> (f32, f32) {
        let Some(push) = self.gone(now) else {
            return (0.0, 1.0);
        };
        match (layer, self.back) {
            (Layer::Shown, false) => (1.0 - push, 1.0),
            (Layer::Leaving, false) => (-PARALLAX * push, 1.0 - push),
            (Layer::Shown, true) => (-PARALLAX * (1.0 - push), push),
            (Layer::Leaving, true) => (push, 1.0),
        }
    }

    /// Beside the list a page does not slide: what leaves fades out, 1 to
    /// 0, while it still shows.
    pub(super) fn fading(&self, now: Instant) -> Option<f32> {
        let out = self.clock.segment(0, motion::OUT);
        (!self.launch && self.leaving.is_some() && out.running(now))
            .then(|| 1.0 - out.progress(now))
    }

    /// Island `index` of the page that arrives beside the list: once what
    /// left has faded, the islands rise in, the nearest first.
    pub(super) fn rising(&self, index: usize, now: Instant) -> Motion {
        if self.launch {
            return self.item(index, now);
        }
        let delay = stagger(motion::OUT, motion::IN_STEP, index.min(STAGGERED));
        let t = decelerate(self.clock.segment(delay, motion::IN).progress(now));
        Motion {
            opacity: t,
            offset: motion::IN_RISE * (1.0 - t),
        }
    }

    pub(super) fn running(&self, now: Instant) -> bool {
        let end = if self.launch {
            stagger(motion::LAUNCH_DELAY, motion::LAUNCH_STEP, STAGGERED) + motion::LAUNCH
        } else {
            // The slide of a narrow window, or the fade and rise of a wide.
            motion::SLIDE.max(stagger(motion::OUT, motion::IN_STEP, STAGGERED) + motion::IN)
        };
        self.clock.segment(end, 0).running(now)
    }
}

/// How much of the window the on-screen keyboard covers, in lp, as the shell
/// moves it from `from` to `to` over `motion`.
pub(super) struct Keyboard {
    pub(super) from: f32,
    pub(super) to: f32,
    pub(super) motion: Tween,
}

impl Keyboard {
    /// The height now, decelerating like the shell's keyboard.
    pub(super) fn height(&self, now: Instant) -> f32 {
        denial_look::lerp(
            self.from,
            self.to,
            ease_out_cubic(self.motion.progress(now)),
        )
    }
}
