//! Which pages are listed now, the lookups by id and key, and the settings
//! the Display and the input deck screens draw under their own controls.

use super::*;

/// Whether a monitor is plugged in beside the phone, as Settings last
/// found: its page is listed only then.
static MONITOR: AtomicBool = AtomicBool::new(false);

pub fn set_monitor(plugged: bool) {
    MONITOR.store(plugged, Ordering::Relaxed);
}

/// Whether Denial has something for a developer, as Settings last found:
/// live development installed or set up, or a shell other than the
/// packaged one.
static DEVELOPER: AtomicBool = AtomicBool::new(false);

pub fn set_developer(offered: bool) {
    DEVELOPER.store(offered, Ordering::Relaxed);
}

/// Whether this machine has Wi-Fi hardware, as Settings last found; so
/// until it has looked.
static WIFI: AtomicBool = AtomicBool::new(true);

pub fn set_wifi(present: bool) {
    WIFI.store(present, Ordering::Relaxed);
}

/// Whether the modem service runs here, as Settings last found; so until
/// it has looked.
static MOBILE: AtomicBool = AtomicBool::new(true);

static LIGHTS: AtomicBool = AtomicBool::new(false);

/// Whether the device has lights of its own, for the Lights page.
pub fn set_lights(present: bool) {
    LIGHTS.store(present, Ordering::Relaxed);
}

pub fn set_mobile(present: bool) {
    MOBILE.store(present, Ordering::Relaxed);
}

/// Whether BlueZ runs here with an adapter, as Settings last found; so
/// until it has looked. An adapter that is off or blocked counts.
static BLUETOOTH: AtomicBool = AtomicBool::new(true);

pub fn set_bluetooth(present: bool) {
    BLUETOOTH.store(present, Ordering::Relaxed);
}

/// Whether the home screen lists `page` now.
pub fn shown(page: &Page) -> bool {
    match page.content {
        Content::Hidden(_) => false,
        Content::Wifi => WIFI.load(Ordering::Relaxed),
        Content::Mobile => MOBILE.load(Ordering::Relaxed),
        Content::Bluetooth => BLUETOOTH.load(Ordering::Relaxed),
        // A hotspot shares over Wi-Fi.
        Content::Unavailable if page.id == "hotspot" => WIFI.load(Ordering::Relaxed),
        Content::Monitor(_) => MONITOR.load(Ordering::Relaxed),
        Content::Plugins => crate::plugins::available(),
        Content::Lights => LIGHTS.load(Ordering::Relaxed),
        Content::Developer => DEVELOPER.load(Ordering::Relaxed),
        _ => true,
    }
}

/// The pages the home screen lists, in their groups' order.
pub fn listed() -> impl Iterator<Item = &'static Page> {
    GROUPS
        .iter()
        .flat_map(|group| group.pages)
        .filter(|page| shown(page))
}

/// The page with id `id`, if it opens.
pub fn page(id: &str) -> Option<&'static Page> {
    listed().find(|page| page.id == id && !matches!(page.content, Content::Unavailable))
}

/// The setting with key `key`.
pub fn find(key: &str) -> Option<&'static Item> {
    items()
        .map(|(_, _, item)| item)
        .find(|item| item.key == key)
}

/// The hours night light's set times can start and end on, as Denial keeps
/// them.
const HOURS: &[&str] = &[
    "00:00", "01:00", "02:00", "03:00", "04:00", "05:00", "06:00", "07:00", "08:00", "09:00",
    "10:00", "11:00", "12:00", "13:00", "14:00", "15:00", "16:00", "17:00", "18:00", "19:00",
    "20:00", "21:00", "22:00", "23:00",
];

/// The Display page's settings under its screen controls, each only on a
/// device that has what it needs: a light sensor, the home screen, or a panel
/// that keeps a picture while off. More of the dark screen's options go last.
/// The first section shows under the brightness slider, the rest after the
/// screen's settings.
pub static DISPLAY_SETTINGS: &[Section] = &[
    lead(&[
        item("display.extraDim", "Extra dim on the brightness slider", Kind::Toggle(false))
            .detail("Below the dimmest backlight, the slider dims the picture further. Waking in bright light undoes it")
            .denial("appearance.extraDim"),
    ]),
    section(
        "Automatic brightness",
        &[
            item("display.autoBrightness", "Follow the light around you", Kind::Toggle(false))
                .detail("Setting the brightness yourself makes it brighter or darker in every light")
                .denial("display.automaticBrightness"),
        ],
    ),
    section(
        "Night light",
        &[
            item("display.nightLight", "Warmer screen at night", Kind::Toggle(false))
                .detail("Takes blue out of the picture. While an app such as wlsunset tints the screen, this shows or hides its tint instead")
                .denial("display.nightLight.enabled"),
            measured("display.nightWarmth", "Warmth", "display.nightLight.warmth", 0.4, 0.0, 1.0, SliderUnit::Percent),
            item(
                "display.nightSchedule",
                "When",
                Kind::Choice(&["Whenever it is on", "Sunset to sunrise", "Set times"], 0),
            )
            .from(Source::Words("display.nightLight.schedule", &["always", "sun", "times"])),
            item("display.nightFrom", "From", Kind::Choice(HOURS, 21))
                .from(Source::Words("display.nightLight.from", HOURS))
                .only("display.nightSchedule", &[2]),
            item("display.nightTo", "Until", Kind::Choice(HOURS, 7))
                .from(Source::Words("display.nightLight.to", HOURS))
                .only("display.nightSchedule", &[2]),
        ],
    ),
    section(
        "Home screen",
        &[
            measured("display.homeLabels", "App name size", "appearance.homeLabelSize", 13.0, 11.0, 18.0, SliderUnit::Count),
        ],
    ),
    section(
        "Gestures",
        &[
            item("display.hidePills", "Hide gesture pills", Kind::Toggle(false))
                .detail("The swipes still work where the pills were")
                .denial("appearance.hideGesturePills"),
        ],
    ),
    section(
        "Always-on display",
        &[
            item("display.aod", "Show the clock while locked", Kind::Toggle(true))
                .detail("The time and date stay on the dark screen. Over a moving wallpaper they stay on black")
                .denial("lockScreen.alwaysOnDisplay"),
            item("display.fingerprintDark", "Show the fingerprint sensor", Kind::Toggle(true))
                .icon(Icon::Fingerprint)
                .detail("Only the sensor's ring stays on the dark screen, so you know where to touch")
                .denial("lockScreen.fingerprintWhileDark")
                .only("display.aod", &[0]),
        ],
    ),
];

pub static INPUT_DECK_CONTROLS: &[Section] = &[lead(&[
    measured(
        "displays.deck-keyboard",
        "Keyboard height",
        "inputDeck.keyboardHeight",
        0.48,
        0.30,
        0.65,
        SliderUnit::Percent,
    ),
    measured(
        "displays.deck-width",
        "Touchpad width",
        "inputDeck.touchpadWidth",
        0.62,
        0.35,
        1.0,
        SliderUnit::Percent,
    ),
    measured(
        "displays.deck-height",
        "Touchpad height",
        "inputDeck.touchpadHeight",
        1.0,
        0.35,
        1.0,
        SliderUnit::Percent,
    ),
    measured(
        "displays.deck-speed",
        "Pointer speed",
        "inputDeck.pointerSpeed",
        1.5,
        0.25,
        4.0,
        SliderUnit::Multiplier,
    ),
    item(
        "displays.deck-scroll",
        "Natural scrolling",
        Kind::Toggle(true),
    )
    .denial("inputDeck.naturalScroll"),
    item("displays.deck-cpu", "Show CPU chart", Kind::Toggle(false)).denial("inputDeck.showCpu"),
    item("displays.deck-gpu", "Show GPU charts", Kind::Toggle(false)).denial("inputDeck.showGpu"),
])];

/// Every setting on a listed page, with its page and section.
pub fn items() -> impl Iterator<Item = (&'static Page, &'static Section, &'static Item)> {
    listed().flat_map(|page| {
        let sections = match page.content {
            Content::Settings(sections)
            | Content::Apps(sections)
            | Content::Android(sections)
            | Content::Monitor(sections) => sections,
            Content::OutputConfiguration => INPUT_DECK_CONTROLS,
            Content::Display => DISPLAY_SETTINGS,
            Content::Wifi
            | Content::Mobile
            | Content::Location
            | Content::Bluetooth
            | Content::Battery
            | Content::Lights
            | Content::Color
            | Content::Input
            | Content::Permissions
            | Content::Profile
            | Content::Environment
            | Content::Shortcuts
            | Content::Plugins
            | Content::AiProviders
            | Content::Developer
            | Content::About
            | Content::AboutDenial
            | Content::Storage
            | Content::Hidden(_)
            | Content::Unavailable => &[],
        };
        sections
            .iter()
            .filter(|section| section.pending.is_none())
            .flat_map(move |section| section.items.iter().map(move |item| (page, section, item)))
    })
}
