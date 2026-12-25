//! What Settings knows of the system it sets, one record a subject, and
//! the dialogs it asks in.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use denial_look_gpui::motion::ContentEnter;
use gpui::{Context, SharedString, Task, Window};

use super::{Settings, wallpapers};
use crate::{
    about, apps, battery, bluetooth, denial, fingerprint, location, mobile, wallpaper, wifi,
};

/// What runs when one of a dialog's options is picked.
pub(super) type OnPick = Rc<dyn Fn(&mut Settings, usize, &mut Window, &mut Context<Settings>)>;
/// What runs when a dialog is confirmed.
pub(super) type OnConfirm = Rc<dyn Fn(&mut Settings, &mut Window, &mut Context<Settings>)>;

/// A dialog on the gesture zone, over the dimmed screen.
#[derive(Clone)]
pub(super) enum Dialog {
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
        _recording: Option<Rc<Task<()>>>,
    },
    Pick {
        title: SharedString,
        options: Vec<SharedString>,
        picked: usize,
        pick: OnPick,
    },
    /// One of a few colours, each with its dot: the accent.
    PickColour {
        title: SharedString,
        options: Vec<(SharedString, u32)>,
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
    /// Sending something off the phone that stayed on it: says what and
    /// where, its go-ahead in the control tier, and only a tap on it goes
    /// ahead; Cancel is the default.
    #[cfg_attr(not(feature = "ai-providers"), allow(dead_code))]
    Widen {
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
    /// The keyring and the PIN: the move, Create keyring with the PIN, and
    /// the keyring following a changed or removed PIN (`keyring_pin`).
    KeyringPin {
        ask: super::keyring_pin::Ask,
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
pub(super) struct Wifi {
    pub(super) state: wifi::State,
    pub(super) link: Option<wifi::Link>,
    /// Read once at least; until then the page shows nothing.
    pub(super) read: bool,
    /// The network being joined from here, by SSID, until it is or fails.
    pub(super) joining: Option<Vec<u8>>,
    /// Why joining a network failed last, by SSID, until it is tried again.
    pub(super) failed: HashMap<Vec<u8>, &'static str>,
}

/// Denial as Settings knows it: its settings document, the panel and the
/// volume.
pub(super) struct Denial {
    pub(super) link: denial::Link,
    /// None while deniald does not answer.
    pub(super) document: Option<serde_json::Value>,
    /// Whether Denial's settings have been read, or found missing, once.
    pub(super) read: bool,
    /// The panel and its brightness, read while the Display page shows.
    pub(super) output: Option<denial::Output>,
    pub(super) brightness: Option<f32>,
    /// The brightness the slider last asked for, and whether a request for
    /// it is on its way.
    pub(super) wanted: Option<u8>,
    pub(super) sending: bool,
    /// The media volume, read while the Sound page shows; as for the
    /// brightness, the level last asked for and whether it is on its way,
    /// and the last request's serial.
    pub(super) volume: Option<f32>,
    pub(super) volume_wanted: Option<u8>,
    pub(super) volume_sending: bool,
    pub(super) volume_serial: u32,
    pub(super) audio_streams: Option<Vec<denial::AudioStream>>,
    pub(super) audio_stream_revision: u64,
    pub(super) audio_stream_writes: usize,
}

impl Denial {
    pub(super) fn prefs(&self) -> Option<denial::Prefs> {
        self.document.as_ref().map(denial::Prefs::of)
    }
}

/// How the lock screen opens, read when the security page shows.
#[derive(Default)]
pub(super) struct Lock {
    /// The lock PIN's length, 0 for the password; None until read, or when
    /// Denial's helper does not answer.
    pub(super) pin_length: Option<u32>,
    /// What the phone's encryption says; None until read, or where the
    /// phone does not encrypt.
    pub(super) encryption: Option<crate::lock::Encryption>,
    /// A change is on its way to the helper.
    pub(super) busy: bool,
}

/// The fingers as Settings knows them.
#[derive(Default)]
pub(super) struct Fingers {
    /// fprintd's names for them; None without a reader, or until read.
    pub(super) enrolled: Option<Vec<String>>,
    /// Whether the reader has been asked once.
    pub(super) read: bool,
    /// The names given to fingerprints, by fprintd's slot.
    pub(super) names: HashMap<String, String>,
    /// The finger being added, while it is.
    pub(super) adding: Option<Adding>,
    /// A finger being removed.
    pub(super) removing: Option<String>,
    /// Denial's fingerprint session, which adds and removes them, and the
    /// task following what it says; open after the PIN, while the
    /// fingerprints show.
    pub(super) session: Option<(fingerprint::Session, Task<()>)>,
}

/// A finger being added and how far it is.
pub(super) struct Adding {
    /// fprintd's slot, and the name it gets once added.
    pub(super) finger: &'static str,
    pub(super) name: String,
    pub(super) progress: fingerprint::Progress,
    /// What the last touch was told, until the next one counts.
    pub(super) again: Option<&'static str>,
    /// Where the sensor is, as `fingerprint::sensor` says.
    pub(super) sensor: Option<[f32; 4]>,
}

/// The wallpapers as Settings knows them.
#[derive(Default)]
pub(super) struct Wallpapers {
    /// What the home and the lock screen show, as the sliders have it.
    now: denial_wallpaper::Current,
    /// What the monitor shows.
    monitor: Option<denial_wallpaper::Picture>,
    /// The pictures that show, small and whole, by their resource.
    previews: HashMap<String, wallpapers::Small>,
    pub(super) choices: Vec<wallpaper::Choice>,
    /// The videos, and whether they have been listed.
    videos: Vec<std::path::PathBuf>,
    videos_read: bool,
    /// Each picture's thumbnail, by its resource, and each video's.
    pub(super) thumbs: HashMap<String, std::path::PathBuf>,
    /// Reading the pictures and making their thumbnails.
    pub(super) reading: Option<Task<()>>,
    /// Listing the videos while their tab shows.
    reading_videos: Option<Task<()>>,
    /// A video can be the wallpaper here, as the screen found when it
    /// opened.
    plays: bool,
    /// The wallpaper folder, as its row names it.
    folder: SharedString,
    /// The video picked, and what is being done with it.
    busy: Option<(std::path::PathBuf, &'static str)>,
    /// Wallpapers on their way to the files.
    setting: usize,
    /// The tab the pictures come from.
    pub(super) tab: wallpapers::Tab,
    pub(super) target_enter: ContentEnter,
    pub(super) tab_enter: ContentEnter,
    pub(super) lock_screen: bool,
    pub(super) status: Option<Vec<String>>,
    pub(super) status_task: Option<Task<()>>,
    /// What Wallhaven offers.
    pub(super) online: wallpapers::Online,
    /// The screen they are for: the monitor by its connector, or None for
    /// the phone.
    pub(super) output: Option<String>,
}

/// What the phone is, read each time About opens.
#[derive(Default)]
pub(super) struct About {
    pub(super) facts: Option<about::Facts>,
    /// Denial's version, once deniald has said it.
    pub(super) denial: Option<String>,
}

/// The storage, read when its page opens.
#[derive(Default)]
pub(super) struct Storage {
    /// Bytes used and in all where the home folder is.
    pub(super) used: Option<(u64, u64)>,
    /// Bytes in the home folder, once counted.
    pub(super) home: Option<u64>,
    /// Counting them.
    pub(super) counting: Option<Task<()>>,
}

/// What the Apps page shows, read when it opens.
#[derive(Default)]
pub(super) struct Installed {
    pub(super) apps: Vec<apps::App>,
    /// Droidloom starts with the session.
    pub(super) droidloom: bool,
}

/// The battery as Settings knows it.
#[derive(Default)]
pub(super) struct Power {
    /// None while UPower does not run.
    pub(super) state: Option<battery::State>,
    pub(super) changing_limits: HashSet<zbus::zvariant::OwnedObjectPath>,
    /// Whether UPower has been read, or found missing, once.
    pub(super) read: bool,
}

/// The mobile network as Settings knows it.
#[derive(Default)]
pub(super) struct Mobile {
    pub(super) state: mobile::State,
    /// None while dmail does not run.
    pub(super) link: Option<mobile::Link>,
    /// Heard from dmail once at least; until then the page shows nothing.
    pub(super) read: bool,
    /// The recovery step running, as its row says it meanwhile.
    pub(super) busy: Option<&'static str>,
    /// Bytes received and sent on the data link, read while the page shows.
    pub(super) traffic: Option<(u64, u64)>,
}

/// The GPS as Settings knows it.
#[derive(Default)]
pub(super) struct Location {
    pub(super) state: location::State,
    /// None while dmail does not run, or has no location.
    pub(super) link: Option<location::Link>,
    /// Heard from dmail once at least; until then the page shows no GPS.
    pub(super) read: bool,
    /// The user has the page locate the phone: Settings asks dmail for
    /// location until the switch goes off or the page closes.
    pub(super) locating: bool,
    /// A Start or Stop on its way to dmail.
    pub(super) asking: bool,
    /// A Wi-Fi location change on its way to dmail.
    pub(super) asking_wifi: bool,
}

/// Bluetooth as Settings knows it.
#[derive(Default)]
pub(super) struct Bluetooth {
    pub(super) state: bluetooth::State,
    /// None while BlueZ does not run.
    pub(super) link: Option<bluetooth::Link>,
    /// Heard from BlueZ once at least; until then the page shows nothing.
    pub(super) read: bool,
    /// The device being paired, connected or disconnected from here, and
    /// what its row says meanwhile.
    pub(super) busy: Option<(String, &'static str)>,
    /// Why the last action on a device failed, by its object, until the
    /// next one.
    pub(super) failed: HashMap<String, &'static str>,
}
