//! The Settings window: its state, what each action does, and how its
//! screens are stacked and animated. The screens are drawn in the modules
//! below, all to Denial's mobile materials (Islands,
//! denial/docs/MOBILE_APP_MATERIALS.md): the home screen lists the pages in
//! group islands; a page holds its settings in section islands; Wi-Fi has
//! its own screens, in `networks`.

mod android;
mod app_info;
mod bound;
mod call_volume;
mod cellular;
mod color;
mod cursor;
mod default_apps;
mod developer;
mod devices;
mod dialogs;
mod display_controls;
mod environment;
mod fingers;
mod follow;
mod frame;
mod home;
mod idle_power;
mod input;
mod lights;
mod monitor;
mod navigate;
mod networks;
mod output_modes;
mod page;
mod panel;
mod parts;
mod permissions;
mod phone;
mod plugin_options;
mod plugins;
mod position;
mod power;
mod privacy;
mod profile;
mod shortcuts;
mod system;
mod wallpapers;
mod welcome;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures_lite::FutureExt;

use denial_look::mobile::{
    CONTENT_EDGE, GROUP_HEIGHT, ISLAND_GAP, ScrollAway, bottom_inset, content_bottom,
};
use denial_look::{INSET, Look, SettingsWatch, Tween, decelerate, ease_out_cubic, motion, stagger};
use denial_look_gpui::input::{Submitted, TextInput};
use denial_look_gpui::{
    Icon, backing, chip, color, control_radius, glass_group, icon, modal_layer, say, shadow, solid,
};
use gpui::{
    AnyElement, App, AsyncApp, Context, Div, ElementId, Entity, FocusHandle, Focusable, Font,
    KeyboardInset, ScrollHandle, SharedString, Stateful, Subscription, Task, WeakEntity, Window,
    actions, div, prelude::*, px,
};

use crate::about;
use crate::apps;
use crate::battery;
use crate::bluetooth;
use crate::catalog::{self, Content, Page};
use crate::clock;
use crate::country;
use crate::denial;
use crate::fingerprint;
use crate::location;
use crate::mobile;
use crate::values::Values;
use crate::wallpaper;
use crate::wifi;

actions!(settings, [Back]);

/// Items past this many arrive together: further ones are off screen.
const STAGGERED: usize = 12;
/// Logical pixels needed for the existing rows and controls in two panes.
const SIDEBAR_WIDTH: f32 = 320.0;
const DETAIL_MIN_WIDTH: f32 = 480.0;
/// A page beside the list is no wider than this: a row's value stays near
/// its name.
const DETAIL_MAX_WIDTH: f32 = 960.0;

#[derive(Clone)]
enum Screen {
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
    /// The wallpapers to pick from for the monitor beside the phone.
    MonitorWallpapers,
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
    /// The options of one plugin, by its page's id.
    PluginOptions {
        page: SharedString,
    },
    /// Battery and charging: the level, the charge limit and bypass
    /// charging, opened from Power or from Battery.
    Charging {
        from_battery: bool,
    },
}

impl PartialEq for Screen {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Screen::Home, Screen::Home)
            | (Screen::SavedNetworks, Screen::SavedNetworks)
            | (Screen::Wallpapers, Screen::Wallpapers)
            | (Screen::MonitorWallpapers, Screen::MonitorWallpapers)
            | (Screen::Fingers, Screen::Fingers)
            | (Screen::Zones, Screen::Zones)
            | (Screen::Countries, Screen::Countries)
            | (Screen::WeatherCountries, Screen::WeatherCountries)
            | (Screen::PushApps, Screen::PushApps)
            | (Screen::SuggestionLanguages, Screen::SuggestionLanguages)
            | (Screen::KeyboardLayouts, Screen::KeyboardLayouts)
            | (Screen::Charging { .. }, Screen::Charging { .. }) => true,
            (Screen::Page(a), Screen::Page(b)) => std::ptr::eq(*a, *b),
            (Screen::Network { id: a, .. }, Screen::Network { id: b, .. }) => a == b,
            (Screen::Device { path: a }, Screen::Device { path: b }) => a == b,
            (Screen::AndroidApp { package: a }, Screen::AndroidApp { package: b }) => a == b,
            (Screen::App { id: a }, Screen::App { id: b }) => a == b,
            (Screen::PluginOptions { page: a }, Screen::PluginOptions { page: b }) => a == b,
            _ => false,
        }
    }
}

impl Screen {
    /// The name its scroll position is kept under.
    fn key(&self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Page(page) => page.id,
            Screen::SavedNetworks => "saved-networks",
            Screen::Network { .. } => "network",
            Screen::Device { .. } => "device",
            Screen::Wallpapers => "wallpapers",
            Screen::MonitorWallpapers => "monitor-wallpapers",
            Screen::Fingers => "fingers",
            Screen::Zones => "zones",
            Screen::Countries => "countries",
            Screen::WeatherCountries => "weather-countries",
            Screen::PushApps => "push-apps",
            Screen::SuggestionLanguages => "suggestion-languages",
            Screen::KeyboardLayouts => "keyboard-layouts",
            Screen::AndroidApp { .. } => "android-app",
            Screen::App { .. } => "app",
            Screen::PluginOptions { .. } => "plugin-options",
            Screen::Charging { .. } => "charging",
        }
    }

    /// The page with id `id`, or a screen other programs open as a page:
    /// `charging`, `android-app:<package>`, or `app:<desktop id>` (an
    /// Android app's id opens its Android screen).
    fn named(id: &str) -> Option<Self> {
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
            return Some(match apps::find(app).and_then(|found| found.android) {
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
            _ => catalog::page(id).map(Screen::Page),
        }
    }

    /// Whether this is the page with id `id`.
    fn is_page(&self, id: &str) -> bool {
        matches!(self, Screen::Page(page) if page.id == id)
    }

    /// Wi-Fi shows networks in range here, so it keeps looking for them.
    fn scans(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Wifi))
            || matches!(self, Screen::SavedNetworks | Screen::Network { .. })
    }

    /// The Display page shows the panel's brightness and refresh rate.
    fn shows_panel(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Display))
    }

    fn shows_mobile(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Mobile))
    }

    /// Bluetooth shows devices nearby here, so it keeps looking for them.
    fn looks(&self) -> bool {
        matches!(self, Screen::Page(page) if matches!(page.content, Content::Bluetooth))
            || matches!(self, Screen::Device { .. })
    }
}

/// Which of the screens drawn at once: the one shown, or the one leaving
/// during a switch, which takes no input.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Shown,
    Leaving,
}

impl Layer {
    fn live(self) -> bool {
        self == Layer::Shown
    }
}

/// Where an island is drawn while its screen comes or goes: faded and moved
/// down by `offset` lp.
#[derive(Clone, Copy)]
struct Motion {
    opacity: f32,
    offset: f32,
}

/// How far the screen pushed aside moves left, in screen widths, as the
/// new one slides over it.
const PARALLAX: f32 = 0.3;

/// How the shown screen came in: at launch, its islands rising one after
/// another; opened from another screen, sliding in from the right over it
/// as it moves left and fades; or back from one, which slides away to the
/// right.
struct Arrival {
    clock: Tween,
    launch: bool,
    back: bool,
    leaving: Option<Screen>,
}

impl Arrival {
    /// Island `index`, counted from the top: only launch moves islands one
    /// by one; a push moves the whole screen.
    fn item(&self, index: usize, now: Instant) -> Motion {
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
    fn group(&self, now: Instant) -> f32 {
        if self.launch {
            self.clock.segment(0, motion::GROUP_FADE).progress(now)
        } else {
            1.0
        }
    }

    /// How far the push has come, 0 to 1, while the leaving screen shows.
    fn gone(&self, now: Instant) -> Option<f32> {
        let push = self.clock.segment(0, motion::SLIDE);
        (self.leaving.is_some() && push.running(now)).then(|| decelerate(push.progress(now)))
    }

    /// Where a screen, and its top group's contents, are during a push:
    /// moved right by so many widths, and faded.
    fn shift(&self, layer: Layer, now: Instant) -> (f32, f32) {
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
    fn fading(&self, now: Instant) -> Option<f32> {
        let out = self.clock.segment(0, motion::OUT);
        (!self.launch && self.leaving.is_some() && out.running(now))
            .then(|| 1.0 - out.progress(now))
    }

    /// Island `index` of the page that arrives beside the list: once what
    /// left has faded, the islands rise in, the nearest first.
    fn rising(&self, index: usize, now: Instant) -> Motion {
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

    fn running(&self, now: Instant) -> bool {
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
struct Keyboard {
    from: f32,
    to: f32,
    motion: Tween,
}

impl Keyboard {
    /// The height now, decelerating like the shell's keyboard.
    fn height(&self, now: Instant) -> f32 {
        denial_look::lerp(
            self.from,
            self.to,
            ease_out_cubic(self.motion.progress(now)),
        )
    }
}

/// What runs when one of a dialog's options is picked.
type OnPick = Rc<dyn Fn(&mut Settings, usize, &mut Window, &mut Context<Settings>)>;
/// What runs when a dialog is confirmed.
type OnConfirm = Rc<dyn Fn(&mut Settings, &mut Window, &mut Context<Settings>)>;

/// A dialog on the gesture zone, over the dimmed screen.
#[derive(Clone)]
enum Dialog {
    /// One of a few options, the picked one marked.
    OutputScale {
        name: String,
    },
    OutputPosition {
        name: String,
    },
    ProfilePhoto {
        image: std::sync::Arc<gpui::Image>,
    },
    TextEdit {
        title: SharedString,
        detail: &'static str,
        valid: Rc<dyn Fn(&str) -> bool>,
        save: Rc<dyn Fn(&mut Settings, String, &mut Context<Settings>)>,
    },
    /// Waits for the shortcut the user presses, for a new one or to change
    /// `existing`. Denial records it while `_recording` lives, so closing
    /// the dialog any way stops it.
    RecordShortcut {
        existing: Option<(String, serde_json::Value)>,
        _recording: Rc<Task<()>>,
    },
    Pick {
        title: SharedString,
        options: Vec<SharedString>,
        picked: usize,
        pick: OnPick,
    },
    /// One of the installed apps, each with its icon.
    PickApp {
        title: SharedString,
        apps: Vec<(SharedString, Option<std::path::PathBuf>)>,
        pick: OnPick,
    },
    /// Something that cannot be undone.
    Confirm {
        title: SharedString,
        consequence: SharedString,
        action: &'static str,
        confirm: OnConfirm,
    },
    /// The password of a network, to join it; `error` says why it is asked
    /// again.
    Password {
        network: wifi::Network,
        error: Option<&'static str>,
    },
    /// A network that does not say its name; `error` says why it is asked
    /// again.
    Hidden {
        error: Option<&'static str>,
    },
    /// The SIM's PIN; `error` says why it is asked again.
    Pin {
        error: Option<&'static str>,
    },
    /// What Settings' Bluetooth agent asks while pairing with `name`.
    Pairing {
        name: SharedString,
        request: bluetooth::Request,
    },
    /// The phone's name, as nearby devices see it.
    Rename,
    /// Whether to keep a screen's new refresh rate or scale, `value`, or go
    /// back to `back`; Denial keeps the change under `token`.
    Keep {
        token: u64,
        value: SharedString,
        back: SharedString,
    },
    /// The account password and a new lock PIN, twice: the first PIN, or
    /// one forgotten. `fingers` when the fingerprints asked for it, which
    /// open once it is set. `error` says why it is asked again.
    LockPin {
        error: Option<&'static str>,
        fingers: bool,
    },
    /// The current lock PIN and a new one, twice.
    ChangePin {
        error: Option<&'static str>,
    },
    /// The lock PIN, before the fingerprints open.
    CheckPin {
        error: Option<&'static str>,
    },
    /// The account password, to remove the lock PIN.
    ClearPin {
        error: Option<&'static str>,
    },
    /// A name for a fingerprint to add, or for `finger`, which can also be
    /// removed here.
    Finger {
        finger: Option<String>,
    },
    /// The date, or the time of day, to set the clock to; `error` says why
    /// it is asked again.
    Clock {
        date: bool,
        error: Option<&'static str>,
    },
    /// The city name for manual weather lookup.
    WeatherCity,
    /// The ntfy server base URL for UnifiedPush.
    PushServer,
    /// An optional auth token or user:password for a private ntfy server.
    PushAuth,
}

/// Wi-Fi as Settings knows it.
#[derive(Default)]
struct Wifi {
    state: wifi::State,
    link: Option<wifi::Link>,
    /// Read once at least; until then the page shows nothing.
    read: bool,
    /// The network being joined from here, by SSID, until it is or fails.
    joining: Option<Vec<u8>>,
    /// Why joining a network failed last, by SSID, until it is tried again.
    failed: HashMap<Vec<u8>, &'static str>,
}

/// Denial as Settings knows it: its settings document, the panel and the
/// volume.
struct Denial {
    link: denial::Link,
    /// None while deniald does not answer.
    document: Option<serde_json::Value>,
    /// Whether Denial's settings have been read, or found missing, once.
    read: bool,
    /// The panel and its brightness, read while the Display page shows.
    output: Option<denial::Output>,
    brightness: Option<f32>,
    /// The brightness the slider last asked for, and whether a request for
    /// it is on its way.
    wanted: Option<u8>,
    sending: bool,
    /// The media volume, read while the Sound page shows; as for the
    /// brightness, the level last asked for and whether it is on its way,
    /// and the last request's serial.
    volume: Option<f32>,
    volume_wanted: Option<u8>,
    volume_sending: bool,
    volume_serial: u32,
    audio_streams: Option<Vec<denial::AudioStream>>,
    audio_stream_revision: u64,
    audio_stream_writes: usize,
}

impl Denial {
    fn prefs(&self) -> Option<denial::Prefs> {
        self.document.as_ref().map(denial::Prefs::of)
    }
}

/// How the lock screen opens, read when the security page shows.
#[derive(Default)]
struct Lock {
    /// The lock PIN's length, 0 for the password; None until read, or when
    /// Denial's helper does not answer.
    pin_length: Option<u32>,
    /// What the phone's encryption says; None until read, or where the
    /// phone does not encrypt.
    encryption: Option<crate::lock::Encryption>,
    /// A change is on its way to the helper.
    busy: bool,
}

/// The fingers as Settings knows them.
#[derive(Default)]
struct Fingers {
    /// fprintd's names for them; None without a reader, or until read.
    enrolled: Option<Vec<String>>,
    /// Whether the reader has been asked once.
    read: bool,
    /// The names given to fingerprints, by fprintd's slot.
    names: HashMap<String, String>,
    /// The finger being added, while it is.
    adding: Option<Adding>,
    /// A finger being removed.
    removing: Option<String>,
    /// Denial's fingerprint session, which adds and removes them, and the
    /// task following what it says; open after the PIN, while the
    /// fingerprints show.
    session: Option<(fingerprint::Session, Task<()>)>,
}

/// A finger being added and how far it is.
struct Adding {
    /// fprintd's slot, and the name it gets once added.
    finger: &'static str,
    name: String,
    progress: fingerprint::Progress,
    /// What the last touch was told, until the next one counts.
    again: Option<&'static str>,
    /// Where the sensor is, as `fingerprint::sensor` says.
    sensor: Option<[f32; 4]>,
}

/// The wallpapers as Settings knows them.
#[derive(Default)]
struct Wallpapers {
    /// What every screen shows, as the shell names it.
    current: Option<String>,
    choices: Vec<wallpaper::Choice>,
    /// Each picture's thumbnail, by its resource, once made.
    thumbs: HashMap<String, std::path::PathBuf>,
    /// Reading the pictures and making their thumbnails.
    reading: Option<Task<()>>,
    /// The tab the pictures come from.
    tab: wallpapers::Tab,
    lock_screen: bool,
    status: Option<Vec<String>>,
    status_task: Option<Task<()>>,
    /// What Wallhaven offers.
    online: wallpapers::Online,
    /// Where the shown wallpaper sits, as the sliders have it.
    placement: wallpaper::Placement,
    /// The screen they are for: the monitor by its connector, or None for
    /// the phone.
    output: Option<String>,
    /// What the monitor shows, for its page's row.
    monitor: Option<String>,
    /// The shown wallpaper whole, for the placement preview: its resource,
    /// the picture and its size.
    preview: Option<(String, std::path::PathBuf, (u32, u32))>,
}

/// What the phone is, read each time About opens.
#[derive(Default)]
struct About {
    facts: Option<about::Facts>,
    /// Denial's version, once deniald has said it.
    denial: Option<String>,
}

/// The storage, read when its page opens.
#[derive(Default)]
struct Storage {
    /// Bytes used and in all where the home folder is.
    used: Option<(u64, u64)>,
    /// Bytes in the home folder, once counted.
    home: Option<u64>,
    /// Counting them.
    counting: Option<Task<()>>,
}

/// What the Apps page shows, read when it opens.
#[derive(Default)]
struct Installed {
    apps: Vec<apps::App>,
    /// Droidloom starts with the session.
    droidloom: bool,
}

/// The battery as Settings knows it.
#[derive(Default)]
struct Power {
    /// None while UPower does not run.
    state: Option<battery::State>,
    changing_limits: HashSet<zbus::zvariant::OwnedObjectPath>,
    /// Whether UPower has been read, or found missing, once.
    read: bool,
}

/// The mobile network as Settings knows it.
#[derive(Default)]
struct Mobile {
    state: mobile::State,
    /// None while dmail does not run.
    link: Option<mobile::Link>,
    /// Heard from dmail once at least; until then the page shows nothing.
    read: bool,
    /// The recovery step running, as its row says it meanwhile.
    busy: Option<&'static str>,
    /// Bytes received and sent on the data link, read while the page shows.
    traffic: Option<(u64, u64)>,
}

/// The GPS as Settings knows it.
#[derive(Default)]
struct Location {
    state: location::State,
    /// None while dmail does not run, or has no location.
    link: Option<location::Link>,
    /// Heard from dmail once at least; until then the page shows no GPS.
    read: bool,
    /// The user has the page locate the phone: Settings asks dmail for
    /// location until the switch goes off or the page closes.
    locating: bool,
    /// A Start or Stop on its way to dmail.
    asking: bool,
    /// A Wi-Fi location change on its way to dmail.
    asking_wifi: bool,
}

/// Bluetooth as Settings knows it.
#[derive(Default)]
struct Bluetooth {
    state: bluetooth::State,
    /// None while BlueZ does not run.
    link: Option<bluetooth::Link>,
    /// Heard from BlueZ once at least; until then the page shows nothing.
    read: bool,
    /// The device being paired, connected or disconnected from here, and
    /// what its row says meanwhile.
    busy: Option<(String, &'static str)>,
    /// Why the last action on a device failed, by its object, until the
    /// next one.
    failed: HashMap<String, &'static str>,
}

pub struct Settings {
    look: Look,
    input: input::Input,
    font: Font,
    focus_handle: FocusHandle,
    values: Values,
    search: Entity<TextInput>,
    /// The home screen's top group holds the search field.
    searching: bool,
    permissions: permissions::Permissions,
    plugins: plugins::Plugins,
    plugin_options: plugin_options::PluginOptions,
    developer: developer::Developer,
    profile: profile::Profile,
    environment_scope: Option<String>,
    environment_editor: environment::Editor,
    /// Narrows the applications listed, names an override and gives it
    /// its value.
    environment_search: Entity<TextInput>,
    environment_name: Entity<TextInput>,
    environment_value: Entity<TextInput>,
    shortcuts: shortcuts::Shortcuts,
    /// The first-start tour, when this is Welcome and not Settings.
    welcome: Option<welcome::Welcome>,
    expanded_sections: HashSet<&'static str>,
    cursors: cursor::Cursors,
    /// Rows are being made for the panel inside an opened card: their
    /// corners follow the panel's, not an island's.
    nested: std::cell::Cell<bool>,
    /// When each element `appearing` builds was first built, by id: kept
    /// while every render builds it, so a fade plays once however the
    /// element is drawn. Ids a render left out are forgotten after it.
    appeared: std::cell::RefCell<Appeared>,
    /// The home screen's top group leaves as the pages scroll on, and comes
    /// back as they scroll back.
    top_away: ScrollAway,
    /// Mirrors `-top_away.away()` so replayed scroll frames can slide the top
    /// group in lockstep without re-rendering the view.
    top_bar_offset: ScrollHandle,
    /// Each screen's scroll position, by `Screen::key`. A page opened afresh
    /// starts at its top; one gone back to is where it was left.
    scrolls: HashMap<&'static str, ScrollHandle>,
    dialog: Option<(Dialog, Tween)>,
    /// The password dialog's field, and whether it shows what is typed.
    password: Entity<TextInput>,
    revealed: bool,
    /// The hidden network dialog's name field.
    hidden_name: Entity<TextInput>,
    /// The SIM PIN dialog's field.
    pin: Entity<TextInput>,
    /// The lock PIN dialogs' fields: the PIN set now, a new one and the new
    /// one again.
    current_pin: Entity<TextInput>,
    new_pin: Entity<TextInput>,
    pin_again: Entity<TextInput>,
    /// The pairing dialog's field, for a PIN or passkey to type.
    code_field: Entity<TextInput>,
    /// The phone's Bluetooth name, while renaming.
    name_field: Entity<TextInput>,
    /// A fingerprint's name, while naming one.
    finger_field: Entity<TextInput>,
    /// The date or the time, while setting the clock.
    clock_field: Entity<TextInput>,
    output_field: Entity<TextInput>,
    /// What to look for on Wallhaven.
    wallhaven_field: Entity<TextInput>,
    /// What to look for among the countries.
    country_field: Entity<TextInput>,
    /// The city name for manual weather lookup.
    city_field: Entity<TextInput>,
    /// The ntfy server URL for UnifiedPush.
    push_server_field: Entity<TextInput>,
    /// Optional auth token for a private ntfy server.
    push_auth_field: Entity<TextInput>,
    /// What to look for among the keyboard layouts.
    layout_field: Entity<TextInput>,
    /// The slider under a finger or the mouse.
    /// The key of the slider the finger holds.
    sliding: Option<ElementId>,
    /// A short note above the gesture zone, until its task hides it.
    notice: Option<(SharedString, Tween, Task<()>)>,
    screen: Screen,
    arrival: Arrival,
    /// The on-screen keyboard, while a field has it.
    keyboard: Keyboard,
    wifi: Wifi,
    mobile: Mobile,
    location: Location,
    power: Power,
    /// The device's own lights, read once: they are part of it.
    lights: Vec<crate::lights::Light>,
    /// Installed on-screen keyboard prediction dictionaries.
    prediction_languages: Vec<String>,
    denial: Denial,
    display_controls: display_controls::DisplayControls,
    output_modes: output_modes::OutputModes,
    color: color::ColorPage,
    lock: Lock,
    fingers: Fingers,
    about: About,
    /// The clock as timedated says; None while it does not answer.
    clock: Option<clock::State>,
    /// Live status of `org.denialwm.Weather` on the session bus, read while
    /// Date and time shows.
    weather: Option<crate::weather::Status>,
    /// Live status of `org.denialwm.Push` on the session bus, read while
    /// Notifications or Registered apps shows.
    push: Option<crate::push::Status>,
    /// The country the Wi-Fi rules follow; None while none is set.
    country: Option<&'static str>,
    storage: Storage,
    installed: Installed,
    /// Settings › Privacy › Recent: the last checks of pictures.
    privacy: privacy::PrivacyState,
    wallpapers: Wallpapers,
    bluetooth: Bluetooth,
    android: android::Android,
    app_info: app_info::AppInfo,
    /// The monitor beside the phone, read every few seconds; None without
    /// one.
    monitor: Option<denial::Monitor>,
    _monitor: Task<()>,
    /// The densities Droidloom gives Android apps by screen, read when the
    /// Monitor or Android page opens.
    densities: crate::droidloom::Densities,
    /// Device pixels per pixel of the window, as the compositor scales it.
    scale: f32,
    /// The window is wide enough for the list beside a page.
    wide: bool,
    /// The window in device pixels, wide by high: the phone's screen.
    window_pixels: (u32, u32),
    _settings: Task<()>,
    _wifi: Task<()>,
    /// Joining a network, until it is joined or fails.
    _joining: Task<()>,
    _mobile: Task<()>,
    _location: Task<()>,
    _power: Task<()>,
    _display: Task<()>,
    /// Reading the panel again every second, while the Display page shows.
    reading_panel: Option<Task<()>>,
    /// Reading the volume again every second, while the Sound page shows.
    reading_volume: Option<Task<()>>,
    call_volume: call_volume::State,
    /// Reading the clock again every second, while Date and time shows.
    reading_clock: Option<Task<()>>,
    /// Reading UnifiedPush state while Notifications or Registered apps shows.
    reading_push: Option<Task<()>>,
    /// Reading the data link's traffic every two seconds, while Mobile
    /// network shows; its times move on meanwhile.
    reading_mobile: Option<Task<()>>,
    /// Unlocking the SIM, until dmail answers.
    _unlocking: Task<()>,
    _bluetooth: Task<()>,
    /// Pairing, connecting or disconnecting a device, until it is done.
    _device_action: Task<()>,
    /// Looks for Bluetooth devices while a Bluetooth screen is shown.
    looking: Option<Task<()>>,
    /// Asks for networks in range every few seconds, while a Wi-Fi screen
    /// shows them.
    scanning: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Settings {
    /// Opens on the home screen, or on the page with id `page`.
    pub fn new(
        page: Option<String>,
        welcome: bool,
        bus: Option<zbus::Connection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let look = Look::load();
        let search = cx.new(|cx| TextInput::new("Search settings", &look, 1, cx));
        let password = cx.new(|cx| {
            let mut input = TextInput::new("Password", &look, 1, cx);
            input.set_secret(true, cx);
            input
        });
        let hidden_name = cx.new(|cx| TextInput::new("Network name", &look, 1, cx));
        let environment_search = cx.new(|cx| TextInput::new("Search applications", &look, 1, cx));
        let environment_name = cx.new(|cx| TextInput::new("e.g. MOZ_ENABLE_WAYLAND", &look, 1, cx));
        let environment_value = cx.new(|cx| TextInput::new("e.g. 1", &look, 1, cx));
        let code_field = cx.new(|cx| TextInput::new("Code", &look, 1, cx));
        let name_field = cx.new(|cx| TextInput::new("Phone name", &look, 1, cx));
        let finger_field = cx.new(|cx| TextInput::new("Fingerprint name", &look, 1, cx));
        let output_field = cx.new(|cx| TextInput::new("", &look, 1, cx));
        let clock_field = cx.new(|cx| TextInput::new("", &look, 1, cx));
        let wallhaven_field = cx.new(|cx| TextInput::new("Search Wallhaven", &look, 1, cx));
        let input = input::Input::new(&look, cx);
        let country_field = cx.new(|cx| TextInput::new("Search countries", &look, 1, cx));
        let city_field = cx.new(|cx| TextInput::new("City name", &look, 1, cx));
        let push_server_field = cx.new(|cx| TextInput::new("https://ntfy.sh", &look, 1, cx));
        let layout_field = cx.new(|cx| TextInput::new("Search layouts", &look, 1, cx));
        let secret = |hint: &str, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(hint, &look, 1, cx);
                input.set_secret(true, cx);
                input
            })
        };
        let push_auth_field = secret("Access token", cx);
        let pin = secret("PIN", cx);
        let current_pin = secret("Current PIN", cx);
        let new_pin = secret("New PIN", cx);
        let pin_again = secret("New PIN again", cx);
        let mut subscriptions = vec![
            cx.observe(&input.layouts, |_, _, cx| cx.notify()),
            cx.observe(&input.options, |_, _, cx| cx.notify()),
            cx.observe(&search, |_, _, cx| cx.notify()),
            cx.observe(&password, |_, _, cx| cx.notify()),
            cx.observe(&hidden_name, |_, _, cx| cx.notify()),
            cx.observe(&environment_search, |_, _, cx| cx.notify()),
            cx.observe(&environment_name, |this, _, cx| this.typed_environment(cx)),
            cx.observe(&environment_value, |this, _, cx| this.typed_environment(cx)),
            cx.subscribe_in(
                &environment_name,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_environment_name(window, cx),
            ),
            cx.subscribe_in(
                &environment_value,
                window,
                |this, _, _: &Submitted, window, cx| this.save_environment_variable(window, cx),
            ),
            cx.observe(&pin, |_, _, cx| cx.notify()),
            cx.observe(&current_pin, |_, _, cx| cx.notify()),
            cx.observe(&new_pin, |_, _, cx| cx.notify()),
            cx.observe(&pin_again, |_, _, cx| cx.notify()),
            cx.observe(&code_field, |_, _, cx| cx.notify()),
            cx.observe(&name_field, |_, _, cx| cx.notify()),
            cx.observe(&finger_field, |_, _, cx| cx.notify()),
            cx.observe(&output_field, |_, _, cx| cx.notify()),
            cx.observe(&clock_field, |_, _, cx| cx.notify()),
            cx.observe(&wallhaven_field, |this, _, cx| this.typed_wallhaven(cx)),
            cx.observe(&country_field, |_, _, cx| cx.notify()),
            cx.observe(&city_field, |_, _, cx| cx.notify()),
            cx.observe(&push_server_field, |_, _, cx| cx.notify()),
            cx.observe(&push_auth_field, |_, _, cx| cx.notify()),
            cx.observe(&layout_field, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &wallhaven_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_wallhaven(window, cx),
            ),
            cx.subscribe_in(
                &output_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(
                &clock_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(&city_field, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(
                &push_server_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(
                &push_auth_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(
                &finger_field,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(&code_field, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(&name_field, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(&pin, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(
                &current_pin,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
            cx.subscribe_in(&new_pin, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(&pin_again, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(&password, window, |this, _, _: &Submitted, window, cx| {
                this.submit_dialog(window, cx)
            }),
            cx.subscribe_in(
                &hidden_name,
                window,
                |this, _, _: &Submitted, window, cx| this.submit_dialog(window, cx),
            ),
        ];
        // Denial stops lifting the window for the keyboard and reports it
        // instead; elsewhere the window stays as it is.
        if window.handle_keyboard_inset() {
            subscriptions.push(cx.observe_keyboard_inset(window, |this, window, cx| {
                this.keyboard_moved(window.keyboard_inset(), window, cx)
            }));
        }
        // Before the first screen is picked: `settings developer` opens its
        // page only where Denial has something for a developer.
        let developer = developer::Developer::at_start();
        let screen = page
            .as_deref()
            .and_then(Screen::named)
            .unwrap_or(Screen::Home);
        let font = gpui::font(look.font_family(&cx.text_system().all_font_names()));
        let arrival = Arrival {
            clock: look.tween(0),
            launch: true,
            back: false,
            leaving: None,
        };
        let keyboard = Keyboard {
            from: 0.0,
            to: 0.0,
            motion: look.tween(0),
        };
        let mut settings = Self {
            look,
            input,
            font,
            focus_handle: cx.focus_handle(),
            values: Values::load(),
            search,
            searching: false,
            permissions: permissions::Permissions::default(),
            plugins: plugins::Plugins::default(),
            plugin_options: plugin_options::PluginOptions::default(),
            developer,
            profile: profile::Profile::default(),
            environment_scope: None,
            environment_editor: environment::Editor::default(),
            environment_search,
            environment_name,
            environment_value,
            shortcuts: shortcuts::Shortcuts::default(),
            welcome: welcome.then(welcome::Welcome::default),
            expanded_sections: HashSet::new(),
            cursors: cursor::Cursors::default(),
            nested: std::cell::Cell::new(false),
            appeared: Default::default(),
            top_away: ScrollAway::default(),
            top_bar_offset: ScrollHandle::new(),
            scrolls: HashMap::new(),
            dialog: None,
            password,
            revealed: false,
            hidden_name,
            pin,
            current_pin,
            new_pin,
            pin_again,
            code_field,
            name_field,
            finger_field,
            clock_field,
            output_field,
            wallhaven_field,
            country_field,
            city_field,
            push_server_field,
            push_auth_field,
            layout_field,
            sliding: None,
            notice: None,
            screen,
            arrival,
            keyboard,
            wifi: Wifi::default(),
            _settings: cx.spawn(async move |this, cx| Self::follow_settings(this, cx).await),
            _wifi: cx.spawn(async move |this, cx| Self::follow_wifi(this, cx).await),
            _joining: Task::ready(()),
            mobile: Mobile::default(),
            _mobile: cx.spawn(async move |this, cx| Self::follow_mobile(this, cx).await),
            location: Location::default(),
            _location: cx.spawn(async move |this, cx| Self::follow_location(this, cx).await),
            power: Power::default(),
            lights: {
                let lights = crate::lights::lights();
                catalog::set_lights(!lights.is_empty());
                lights
            },
            prediction_languages: crate::language::prediction_languages(),
            _power: cx.spawn(async move |this, cx| Self::follow_power(this, cx).await),
            denial: Denial {
                link: denial::Link::new(),
                document: None,
                read: false,
                output: None,
                brightness: None,
                wanted: None,
                sending: false,
                volume: None,
                volume_wanted: None,
                volume_sending: false,
                volume_serial: 0,
                audio_streams: None,
                audio_stream_revision: 0,
                audio_stream_writes: 0,
            },
            display_controls: display_controls::DisplayControls::default(),
            output_modes: output_modes::OutputModes::default(),
            color: color::ColorPage::default(),
            lock: Lock::default(),
            fingers: Fingers::default(),
            // The home screen names the model under About.
            about: About {
                facts: Some(about::read()),
                denial: None,
            },
            clock: None,
            weather: None,
            push: None,
            storage: Storage::default(),
            installed: Installed::default(),
            privacy: Default::default(),
            wallpapers: Wallpapers {
                current: wallpaper::current(None),
                ..Wallpapers::default()
            },
            _display: cx.spawn(async move |this, cx| Self::follow_display(this, cx).await),
            reading_panel: None,
            reading_volume: None,
            call_volume: call_volume::State::new(bus),
            reading_clock: None,
            reading_push: None,
            country: country::read(),
            reading_mobile: None,
            _unlocking: Task::ready(()),
            bluetooth: Bluetooth::default(),
            android: android::Android::default(),
            app_info: app_info::AppInfo::default(),
            monitor: None,
            densities: Default::default(),
            _monitor: cx.spawn_in(window, async move |this, cx| {
                Self::follow_monitor(this, cx).await
            }),
            scale: 1.0,
            wide: false,
            window_pixels: (0, 0),
            _bluetooth: cx.spawn_in(window, async move |this, cx| {
                Self::follow_bluetooth(this, cx).await
            }),
            _device_action: Task::ready(()),
            looking: None,
            scanning: None,
            _subscriptions: subscriptions,
        };
        if !welcome && !settings.screen.is_page("sound") {
            settings.read_call_volume(cx);
        }
        settings.follow_screen(cx);
        settings
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        self.scale = window.scale_factor();
        let viewport = window.viewport_size();
        self.window_pixels = (
            (f32::from(viewport.width) * self.scale).round() as u32,
            (f32::from(viewport.height) * self.scale).round() as u32,
        );
        self.follow_turn(cx);
        if self.animating(now) {
            window.request_animation_frame();
        }
        let root = self.render_root(window, now, cx);
        if self.appeared.borrow_mut().finish_render() {
            window.request_animation_frame();
        }
        root
    }
}

/// Ids `appearing` built in this render and in the ones before it.
#[derive(Default)]
struct Appeared {
    since: HashMap<gpui::ElementId, Instant>,
    built: HashSet<gpui::ElementId>,
    fading: bool,
}

impl Appeared {
    /// How long ago `id` was first built, counting this render.
    fn age(&mut self, id: gpui::ElementId, now: Instant) -> Duration {
        let since = *self.since.entry(id.clone()).or_insert(now);
        self.built.insert(id);
        now.saturating_duration_since(since)
    }

    /// Forgets the ids this render did not build; true while one fades.
    fn finish_render(&mut self) -> bool {
        let built = std::mem::take(&mut self.built);
        self.since.retain(|id, _| built.contains(id));
        std::mem::take(&mut self.fading)
    }
}

impl Settings {
    fn render_root(
        &mut self,
        window: &mut Window,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        self.wide = width >= SIDEBAR_WIDTH + DETAIL_MIN_WIDTH;
        let root = div()
            .size_full()
            .relative()
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::back))
            .bg(backing(&self.look))
            .font(self.font.clone())
            .text_color(solid(self.look.palette.foreground));
        if self.welcome.is_some() {
            return root.child(self.welcome_layout(width, cx));
        }
        if self.wide {
            return root
                .child(self.wide_layout(width, now, cx))
                .children(self.sensor_ring(viewport));
        }
        self.follow_scroll();
        let leaving = self
            .arrival
            .leaving
            .clone()
            .filter(|_| self.arrival.gone(now).is_some())
            .map(|screen| self.layer(&screen, Layer::Leaving, width, now, cx));
        let screen = self.screen.clone();
        let shown = self.layer(&screen, Layer::Shown, width, now, cx);
        root.children(leaving)
            .child(shown)
            .child(self.top_group(width, now, cx))
            .children(self.sensor_ring(viewport))
    }
}
