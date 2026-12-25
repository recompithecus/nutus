//! The Settings window: its state, what each action does, and how its
//! screens are stacked and animated. The screens are drawn in the modules
//! below, all to Denial's mobile materials (Islands,
//! denial/docs/MOBILE_APP_MATERIALS.md): the home screen lists the pages in
//! group islands; a page holds its settings in section islands; Wi-Fi has
//! its own screens, in `networks`.

mod accent;
mod ai;
mod always_on;
mod android;
mod app_info;
mod app_slots;
mod bound;
mod call_volume;
mod cellular;
mod color;
mod controls;
mod cursor;
mod data_chart;
mod data_saver;
mod data_usage;
mod default_apps;
mod developer;
mod devices;
mod dictation;
mod dictation_screens;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod lengths_tests;
mod dialogs;
mod display_controls;
mod environment;
mod extra_dim;
#[cfg(test)]
mod fake_denial;
mod fields;
mod fingers;
mod home;
mod idle_power;
mod input;
mod keyring;
mod kit;
mod layout;
mod lights;
mod lock_preview;
mod menu;
mod monitor;
mod networks;
mod output_modes;
mod page;
mod panel;
mod parts;
mod permissions;
mod phone;
mod plan;
mod plugin_options;
mod plugins;
mod position;
mod power;
mod profile;
mod schedule;
mod screen;
#[cfg(test)]
mod scroll_tests;
mod shortcuts;
mod state;
mod surfaces;
mod system;
#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod test_window;
mod theme_list;
mod themes;
mod tones;
mod wallpapers;
mod welcome;

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use futures_lite::FutureExt;

use denial_look::mobile::{group_height, ScrollAway, bottom_inset, content_bottom};
use denial_look::{gutter, Look, SettingsWatch, motion};
use denial_look_gpui::input::{Submitted, TextInput};
use denial_look_gpui::motion::{Notice, Overlay};
use denial_look_gpui::{
    Icon, Item, backing, chip, color, control, grow_count, icon, island_list, list_state,
    modal_layer, say, shadow, solid, trusted,
};
use gpui::{
    AnyElement, App, AsyncApp, Context, Div, ElementId, Entity, FocusHandle, Focusable, Font,
    KeyboardInset, ListState, ScrollHandle, SharedString, Stateful, Subscription, Task, WeakEntity,
    Window, actions, div, prelude::*, px,
};

use crate::about;
use crate::battery;
use crate::bluetooth;
use crate::catalog::{self, Content};
use crate::clock;
use crate::country;
use crate::denial;
use crate::mobile;
use crate::values::Values;
use crate::wallpaper;
use crate::wifi;

use layout::Appeared;
use screen::{Arrival, Keyboard, Layer, Motion, Screen};
use state::{
    About, Adding, Bluetooth, Denial, Dialog, Fingers, Installed, Location, Lock, Mobile, OnPick,
    Power, Storage, Wallpapers, Wifi,
};

actions!(settings, [Back]);

/// Items past this many arrive together: further ones are off screen.
const STAGGERED: usize = 12;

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
    _plugin_pages: Task<()>,
    /// The Dark mode plugin's schedule, read while Display shows.
    schedule: schedule::Schedule,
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
    /// The installed themes, read while Wallpaper and style or Theme shows.
    themes: themes::Themes,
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
    /// Every text field below and the modules' own, for a change of look.
    fields: fields::Fields,
    /// The same of the screens that are virtual lists.
    lists: HashMap<&'static str, ListState>,
    dialog: Overlay<Dialog>,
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
    /// What to look for among the apps of a picker.
    app_field: Entity<TextInput>,
    /// The slider under a finger or the mouse.
    /// The key of the slider the finger holds.
    sliding: Option<ElementId>,
    /// Where a finger sliding sideways is across the window: GPUI gives
    /// its pan as steps from where it started.
    slid_to: gpui::Pixels,
    /// GPUI sends a second stream of scroll steps after a sideways release.
    slider_momentum: std::rc::Rc<std::cell::Cell<bool>>,
    /// A short note above the gesture zone, until its task hides it.
    notice: Notice<SharedString>,
    notice_seq: u64,
    _notice_timer: Task<()>,
    screen: Screen,
    arrival: Arrival,
    /// The on-screen keyboard, while a field has it.
    keyboard: Keyboard,
    wifi: Wifi,
    mobile: Mobile,
    data_usage: data_usage::DataUsage,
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
    /// AI providers' screens: what they show and Add provider's form.
    #[cfg_attr(not(feature = "ai-providers"), allow(dead_code))]
    ai: ai::Ai,
    /// Lock screen and security › Keyring.
    keyring: keyring::KeyringPage,
    dictation: dictation::Dictation,
    wallpapers: Wallpapers,
    tones: tones::Tones,
    always_on: always_on::State,
    slots: app_slots::Slots,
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
    /// How the window is laid out, from its size: `plan::plan`.
    plan: plan::Plan,
    /// The input the window is laid out for: a finger or a pointer.
    device_input: denial_look::Input,
    /// Where the last tap was, in the window: a menu opens there.
    last_tap: gpui::Point<gpui::Pixels>,
    /// The window in device pixels, wide by high: the phone's screen.
    window_pixels: (u32, u32),
    _settings: Task<()>,
    _wifi: Task<()>,
    /// Joining a network, until it is joined or fails.
    _joining: Task<()>,
    _mobile: Task<()>,
    _usage: Task<()>,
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
        // Before the first field is made, so it knows them all.
        let fields = fields::Fields::gather(cx);
        let search = cx.new(|cx| {
            let mut field = TextInput::new("Search settings", &look, 1, cx);
            // Search text is a row title's size, as the theme gives it.
            field.set_text_size(look.theme.type_scale.title.at(kit::device_input()), cx);
            field
        });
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
        let ai = ai::Ai::new(&look, cx);
        let country_field = cx.new(|cx| TextInput::new("Search countries", &look, 1, cx));
        let city_field = cx.new(|cx| TextInput::new("City name", &look, 1, cx));
        let push_server_field = cx.new(|cx| TextInput::new("https://ntfy.sh", &look, 1, cx));
        let app_field = cx.new(|cx| TextInput::new("Search applications", &look, 1, cx));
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
            cx.observe(&app_field, |this, _, cx| this.fill_slot(cx)),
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
        subscriptions.push(cx.observe_window_visibility(window, |this, seen, _, cx| {
            this.themes_seen(seen.is_visible(), cx)
        }));
        // A tone being tried stops as the person turns to something else.
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.stop_tone(cx);
            }
        }));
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
        let font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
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
        let welcome_state = welcome.then(|| welcome::Welcome::new(&look));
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
            _plugin_pages: cx.spawn(async move |this, cx| Self::find_plugin_pages(this, cx).await),
            schedule: schedule::Schedule::default(),
            developer,
            profile: profile::Profile::default(),
            environment_scope: None,
            environment_editor: environment::Editor::default(),
            environment_search,
            environment_name,
            environment_value,
            shortcuts: shortcuts::Shortcuts::default(),
            themes: themes::Themes::default(),
            welcome: welcome_state,
            expanded_sections: HashSet::new(),
            cursors: cursor::Cursors::default(),
            nested: std::cell::Cell::new(false),
            appeared: Default::default(),
            top_away: ScrollAway::default(),
            top_bar_offset: ScrollHandle::new(),
            scrolls: HashMap::new(),
            fields,
            lists: HashMap::new(),
            dialog: Overlay::default(),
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
            app_field,
            sliding: None,
            slid_to: gpui::Pixels::ZERO,
            slider_momentum: Default::default(),
            notice: Notice::default(),
            notice_seq: 0,
            _notice_timer: Task::ready(()),
            screen,
            arrival,
            keyboard,
            wifi: Wifi::default(),
            _settings: cx.spawn(async move |this, cx| Self::follow_settings(this, cx).await),
            _wifi: cx.spawn(async move |this, cx| Self::follow_wifi(this, cx).await),
            _joining: Task::ready(()),
            mobile: Mobile::default(),
            _mobile: cx.spawn(async move |this, cx| Self::follow_mobile(this, cx).await),
            data_usage: Default::default(),
            _usage: cx.spawn(async move |this, cx| Self::follow_usage(this, cx).await),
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
            ai,
            keyring: keyring::KeyringPage::default(),
            dictation: dictation::Dictation::default(),
            wallpapers: Wallpapers::default(),
            tones: tones::Tones::default(),
            always_on: always_on::State::default(),
            slots: app_slots::Slots::default(),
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
            plan: plan::Plan::default(),
            device_input: kit::device_input(),
            last_tap: Default::default(),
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
        settings.settle_theme(cx);
        settings.follow_screen(cx);
        settings
    }

    /// Takes Denial's look afresh whenever its settings change.
    async fn follow_settings(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let mut watch = match SettingsWatch::new() {
            Ok(watch) => watch,
            Err(error) => return eprintln!("settings: following Denial's settings: {error}"),
        };
        loop {
            if let Err(error) = watch.changed().await {
                return eprintln!("settings: following Denial's settings: {error}");
            }
            let look = cx.background_spawn(async { Look::load() }).await;
            let taken = this.update(cx, |view, cx| view.receive_look(look, cx));
            if taken.is_err() {
                return;
            }
        }
    }

    fn take_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
        self.fields.restyle(&look, cx);
        let size = self.m(look.theme.type_scale.title);
        self.search
            .update(cx, |search, cx| search.set_text_size(size, cx));
        self.look = look;
        self.settle_theme(cx);
        cx.notify();
    }

    /// Follows the Wi-Fi manager for as long as the window lives.
    async fn follow_wifi(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(wifi::follow(updates));
        while let Ok(update) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                match update {
                    wifi::Update::Link(link) => view.wifi.link = link,
                    wifi::Update::State(state) => {
                        catalog::set_wifi(state.device.is_some());
                        view.wifi.state = state;
                        view.wifi.read = true;
                    }
                }
                cx.notify();
            });
            if taken.is_err() {
                return;
            }
        }
    }

    /// Follows dmail for as long as the window lives.
    async fn follow_mobile(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(mobile::follow(updates));
        while let Ok(update) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                let (link, state) = update.unzip();
                let mobile = &mut view.mobile;
                mobile.state = state.unwrap_or_default();
                mobile.traffic = mobile::traffic(&mobile.state.interface);
                mobile.link = link;
                mobile.read = true;
                catalog::set_mobile(mobile.link.is_some());
                cx.notify();
            });
            if taken.is_err() {
                return;
            }
        }
    }

    async fn follow_display(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let Ok(link) = this.update(cx, |view, _| view.denial.link.clone()) else {
            return;
        };
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(denial::follow(link, updates));
        while let Ok(document) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                view.denial.document = document;
                view.denial.read = true;
                view.list_themes(cx);
                view.follow_lock_wallpaper(cx);
                view.follow_tones(cx);
                view.follow_slots(cx);
                cx.notify();
            });
            if taken.is_err() {
                return;
            }
        }
    }

    async fn follow_power(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        // Whether the Power page offers hibernating, asked beside the
        // battery so a slow logind holds neither up.
        let sleeps = this.clone();
        cx.spawn(async move |cx| {
            idle_power::probe_sleeps().await;
            crate::light_sensor::probe().await;
            let _ = sleeps.update(cx, |_, cx| cx.notify());
        })
        .detach();
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(battery::follow(updates));
        while let Ok(state) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                view.power.state = state;
                view.power.read = true;
                cx.notify();
            });
            if taken.is_err() {
                return;
            }
        }
    }

    /// Follows BlueZ for as long as the window lives, and answers its
    /// pairing questions.
    async fn follow_bluetooth(this: WeakEntity<Self>, cx: &mut gpui::AsyncWindowContext) {
        let (updates, received) = async_channel::unbounded();
        let (requests, asked) = async_channel::unbounded();
        let _follow = cx.background_spawn(bluetooth::follow(updates, requests));
        loop {
            let next = async { received.recv().await.map(Ok) }
                .or(async { asked.recv().await.map(Err) })
                .await;
            let taken = match next {
                Ok(Ok(update)) => this.update(cx, |view, cx| {
                    let bt = &mut view.bluetooth;
                    let (link, state) = update.unzip();
                    bt.link = link;
                    bt.state = state.unwrap_or_default();
                    bt.read = true;
                    catalog::set_bluetooth(bt.state.adapter.is_some());
                    cx.notify();
                }),
                Ok(Err(request)) => this.update_in(cx, |view, window, cx| {
                    view.pairing_request(request, window, cx)
                }),
                Err(_) => return,
            };
            if taken.is_err() {
                return;
            }
        }
    }

    /// Shows the page with id `id` when asked from outside, by
    /// `settings <page>` while Settings runs.
    pub fn show_page(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match Screen::named(id) {
            Some(screen) => self.open(screen, window, cx),
            None => eprintln!("settings: no page {id}"),
        }
    }

    fn open(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        self.open_at(screen, false, window, cx);
    }

    /// Switches to `screen`: the shown one leaves as the new one arrives, in
    /// reverse when going `back`.
    fn open_at(&mut self, screen: Screen, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if screen == self.screen {
            return;
        }
        if let Some(Dialog::RecordShortcut { _recording, .. }) = self.dialog.shown_mut() {
            *_recording = None;
        }
        self.dialog.dismiss_now();
        self.sliding = None;
        self.slider_momentum.set(false);
        let leaving = std::mem::replace(&mut self.screen, screen);
        if !back {
            self.scrolls.insert(self.screen.key(), ScrollHandle::new());
            if self.screen == Screen::Themes {
                self.themes.list.to_top();
            }
            self.lists.remove(self.screen.key());
        }
        self.top_away = ScrollAway::shown(self.scrolled(&self.screen).unwrap_or(0.0));
        self.arrival = Arrival {
            clock: self.look.tween(0),
            launch: false,
            back,
            leaving: Some(leaving),
        };
        self.follow_screen(cx);
        // A page closes the on-screen keyboard; search keeps its text.
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// Scans for networks while a Wi-Fi screen is shown, and looks for
    /// Bluetooth devices while a Bluetooth one is; each stops after.
    fn follow_screen(&mut self, cx: &mut Context<Self>) {
        self.follow_scanning(cx);
        self.follow_looking(cx);
        self.follow_panel(cx);
        self.follow_display_controls(cx);
        self.follow_output_modes(cx);
        self.follow_color(cx);
        self.follow_permissions(cx);
        self.follow_locating(cx);
        self.follow_plugins(cx);
        self.follow_plugin_options(cx);
        self.follow_schedule(cx);
        self.follow_developer(cx);
        self.follow_profile(cx);
        self.follow_shortcuts(cx);
        self.follow_themes(cx);
        self.follow_volume(cx);
        self.follow_tones(cx);
        self.follow_slots(cx);
        self.follow_input(cx);
        self.follow_clock(cx);
        self.follow_push(cx);
        self.follow_traffic(cx);
        self.follow_android(cx);
        self.follow_app_info(cx);
        if self.screen.is_page("storage") {
            self.read_storage(cx);
        }
        if self.screen.is_page("apps")
            || self.screen.is_page("battery")
            || self.screen.is_page("power")
            || self.screen.is_page("permissions")
            || self.screen.is_page("remote-control")
            || self.screen.is_page("location")
            || self.screen.is_page("environment")
            || self.screen.is_page("shortcuts")
            || self.screen.is_page("security")
            || matches!(self.screen, Screen::Slot(_))
            || matches!(self.screen, Screen::Charging { .. })
        {
            self.read_apps(cx);
        }
        if self.screen.is_page("time") || self.screen == Screen::Countries {
            self.country = country::read();
        }
        if self.screen.is_page("security") {
            self.read_lock(cx);
        }
        if self.screen.is_page("display")
            || self.screen.is_page("security")
            || matches!(self.screen, Screen::AlwaysOn { .. })
        {
            self.read_current();
            self.read_always_on(cx);
        }
        if self.screen.is_page("about") {
            self.read_about(cx);
        }
        if self.screen.is_page("style") {
            self.read_current();
            self.read_previews(cx);
            self.read_cursors(cx);
        }
        if self.screen.is_page("monitor") {
            self.read_current();
            self.read_densities();
        }
        if self.screen.is_page("android") {
            self.read_densities();
        }
        self.follow_wallpaper_status(cx);
        match self.screen {
            Screen::Wallpapers | Screen::PlaceWallpaper { .. } => self.read_wallpapers(None, cx),
            Screen::MonitorWallpapers => {
                let output = self.monitor.as_ref().map(|monitor| monitor.name.clone());
                self.read_wallpapers(output, cx)
            }
            _ => {}
        }
        self.read_videos(cx);
        if self.screen == Screen::Fingers {
            self.read_fingers(cx);
        } else {
            self.fingers.adding = None;
            self.fingers.removing = None;
            self.fingers.session = None;
        }
    }

    /// The shade changes the brightness too, so the Display page reads the
    /// panel again every second.
    fn follow_panel(&mut self, cx: &mut Context<Self>) {
        if !self.screen.shows_panel() {
            self.reading_panel = None;
            return;
        }
        if self.reading_panel.is_some() {
            return;
        }
        self.reading_panel = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(link) = this.update(cx, |view, _| view.denial.link.clone()) else {
                    return;
                };
                let panel = Self::read_panel(link).await;
                if this
                    .update(cx, |view, cx| view.take_panel(panel, cx))
                    .is_err()
                {
                    return;
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
        }));
    }

    /// Until there is Wi-Fi to scan with, it looks again every second.
    fn follow_scanning(&mut self, cx: &mut Context<Self>) {
        if !self.screen.scans() {
            self.scanning = None;
            return;
        }
        if self.scanning.is_some() {
            return;
        }
        self.scanning = Some(cx.spawn(async move |this, cx| {
            loop {
                let asked = this.update(cx, |view, _| {
                    let wifi = &view.wifi;
                    let device = wifi.state.device.clone().filter(|_| wifi.state.enabled);
                    wifi.link.clone().zip(device)
                });
                let wait = match asked {
                    Ok(Some((link, device))) => {
                        link.scan(&device).await;
                        wifi::RESCAN
                    }
                    Ok(None) => Duration::from_secs(1),
                    Err(_) => return,
                };
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    /// Discovery stops when the controller does, so it is asked again every
    /// few seconds; on leaving, it stops.
    fn follow_looking(&mut self, cx: &mut Context<Self>) {
        if !self.screen.looks() {
            if self.looking.take().is_some() {
                let bt = &self.bluetooth;
                if let Some((link, adapter)) = bt.link.clone().zip(bt.state.adapter.clone()) {
                    cx.background_spawn(async move { link.stop_looking(&adapter).await })
                        .detach();
                }
            }
            return;
        }
        if self.looking.is_some() {
            return;
        }
        self.looking = Some(cx.spawn(async move |this, cx| {
            loop {
                let asked = this.update(cx, |view, _| {
                    let bt = &view.bluetooth;
                    let adapter = bt.state.adapter.clone().filter(|adapter| adapter.powered);
                    bt.link.clone().zip(adapter)
                });
                let wait = match asked {
                    Ok(Some((link, adapter))) => {
                        if let Err(error) = link.look(&adapter).await {
                            eprintln!("settings: looking for Bluetooth devices: {error}");
                        }
                        bluetooth::REDISCOVER
                    }
                    Ok(None) => Duration::from_secs(1),
                    Err(_) => return,
                };
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    /// The screen Back goes to from `screen`.
    fn parent(screen: &Screen) -> Screen {
        let wifi = catalog::page("wifi").map_or(Screen::Home, Screen::Page);
        match screen {
            Screen::Network {
                from_saved: true, ..
            } => Screen::SavedNetworks,
            Screen::Network { .. } | Screen::SavedNetworks => wifi,
            Screen::Device { .. } => catalog::page("bluetooth").map_or(Screen::Home, Screen::Page),
            Screen::Wallpapers | Screen::Themes => {
                catalog::page("style").map_or(Screen::Home, Screen::Page)
            }
            Screen::PlaceWallpaper { .. } => Screen::Wallpapers,
            Screen::MonitorWallpapers => {
                catalog::page("monitor").map_or(Screen::Home, Screen::Page)
            }
            Screen::AlwaysOn { from_lock } => {
                catalog::page(if *from_lock { "security" } else { "display" })
                    .map_or(Screen::Home, Screen::Page)
            }
            Screen::Slot(slot) => catalog::page(slot.page()).map_or(Screen::Home, Screen::Page),
            Screen::Tones(_) => catalog::page("sound").map_or(Screen::Home, Screen::Page),
            Screen::Fingers => catalog::page("security").map_or(Screen::Home, Screen::Page),
            Screen::Zones | Screen::Countries | Screen::WeatherCountries => {
                catalog::page("time").map_or(Screen::Home, Screen::Page)
            }
            Screen::PushApps => catalog::page("notifications").map_or(Screen::Home, Screen::Page),
            Screen::SuggestionLanguages | Screen::KeyboardLayouts => {
                catalog::page("language").map_or(Screen::Home, Screen::Page)
            }
            Screen::AndroidApp { .. } => {
                catalog::page("android").map_or(Screen::Home, Screen::Page)
            }
            Screen::App { .. } => catalog::page("apps").map_or(Screen::Home, Screen::Page),
            Screen::PluginOptions {
                page,
                part: Some(_),
            } => Screen::PluginOptions {
                page: page.clone(),
                part: None,
            },
            Screen::PluginOptions { .. } => {
                catalog::page("plugins").map_or(Screen::Home, Screen::Page)
            }
            Screen::Charging { from_battery } => {
                catalog::page(if *from_battery { "battery" } else { "power" })
                    .map_or(Screen::Home, Screen::Page)
            }
            Screen::Ai(ai) => ai.parent(),
            Screen::Keyring => catalog::page("security").map_or(Screen::Home, Screen::Page),
            Screen::DataUsage => catalog::page("mobile").map_or(Screen::Home, Screen::Page),
            Screen::SpeechModels => catalog::page("language").map_or(Screen::Home, Screen::Page),
            Screen::SpeechModel { .. } => Screen::SpeechModels,
            Screen::Home | Screen::Page(_) => Screen::Home,
        }
    }

    /// Denial's Back gesture, Escape and the top group's back button: undoes
    /// the innermost state. A dialog closes; then search ends and its field
    /// clears; then a screen goes back to the one it came from; at home, the
    /// window closes.
    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.welcome.is_some() {
            self.welcome_back(cx);
        } else if self.dialog.is_open() {
            self.dismiss(window, cx);
        } else if (self.searching || (self.wide && !self.search.read(cx).text().is_empty()))
            && (self.screen == Screen::Home
                || self.search.read(cx).focus_handle(cx).is_focused(window))
        {
            self.end_search(window, cx);
        } else if self.screen == Screen::Home {
            window.remove_window();
        } else {
            let parent = Self::parent(&self.screen);
            self.open_at(parent, true, window, cx);
        }
    }

    fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = true;
        self.top_away = ScrollAway::shown(self.scrolled(&Screen::Home).unwrap_or(0.0));
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.search.update(cx, |search, cx| search.clear(cx));
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// The scroll position of `screen`, made when first asked for.
    fn scroll(&mut self, screen: &Screen) -> ScrollHandle {
        self.scrolls.entry(screen.key()).or_default().clone()
    }

    /// How many items `screen` has, for one that is a virtual list.
    fn listed(&self, screen: &Screen) -> Option<usize> {
        match screen {
            Screen::Slot(_) => Some(self.slots_len()),
            Screen::Tones(_) => Some(self.tones_len()),
            _ if screen.shows_wallpapers() => Some(self.wallpapers_len(screen)),
            _ => None,
        }
    }

    /// Item `ix` of `screen`, a virtual list in a column `width` wide.
    fn list_item(
        &self,
        screen: &Screen,
        ix: usize,
        width: f32,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Item {
        match screen {
            Screen::Slot(slot) => self.slots_item(*slot, ix, layer.live(), cx),
            Screen::Tones(kind) => self.tones_item(*kind, ix, layer.live(), cx),
            _ if screen.shows_wallpapers() => {
                self.wallpapers_item(screen, ix, width, layer.live(), cx)
            }
            _ => Item::None,
        }
    }

    /// The column of `screen`, a virtual list of `count` items, `top` and
    /// `bottom` lp clear at its ends.
    fn list(
        &mut self,
        screen: &Screen,
        count: usize,
        layer: Layer,
        width: f32,
        (top, bottom): (f32, f32),
        cx: &mut Context<Self>,
    ) -> gpui::List {
        let state = self
            .lists
            .entry(screen.key())
            .or_insert_with(|| list_state(count));
        grow_count(state, count);
        let state = state.clone();
        let screen = screen.clone();
        island_list(&state, &self.look, top, bottom, cx, move |view, ix, _, cx| {
            view.list_item(&screen, ix, width, layer, cx)
        })
    }

    /// How far `screen` is scrolled, lp, once it has been drawn.
    fn scrolled(&self, screen: &Screen) -> Option<f32> {
        self.scrolls
            .get(screen.key())
            .map(|scroll| -f32::from(scroll.offset().y))
    }

    /// Moves the top group with the home screen's scroll. It stays while
    /// searching, and on pages.
    fn follow_scroll(&mut self) {
        match self.scrolled(&self.screen) {
            Some(offset) if self.screen == Screen::Home && !self.searching => {
                self.top_away.follow(offset, gutter() + group_height());
            }
            offset => self.top_away = ScrollAway::shown(offset.unwrap_or(0.0)),
        }
        self.top_bar_offset
            .set_offset(gpui::point(px(0.), px(-self.top_away.away())));
    }

    fn show(&mut self, dialog: Dialog, cx: &mut Context<Self>) {
        if let Some(Dialog::RecordShortcut { _recording, .. }) = self.dialog.shown_mut() {
            *_recording = None;
        }
        let duration = match dialog {
            Dialog::Pick { .. } | Dialog::PickColour { .. } => self.theme().timing.quick,
            _ => self.theme().timing.dim,
        };
        self.dialog.open_with(dialog, duration, &self.look);
        cx.notify();
    }

    pub(super) fn close_dialog(&mut self) {
        if let Some(Dialog::RecordShortcut { _recording, .. }) = self.dialog.shown_mut() {
            *_recording = None;
        }
        self.dialog.close_with(self.theme().timing.out, &self.look);
    }

    /// Closes the dialog, and the keyboard with it. A password or PIN typed
    /// in it goes too.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Closing a pairing question answers it: no.
        if matches!(self.dialog.active(), Some(Dialog::Pairing { .. })) {
            return self.answer_pairing(None, window, cx);
        }
        // Closing the refresh-rate question goes back to the old rate.
        if let Some(Dialog::Keep { token, .. }) = self.dialog.active().cloned() {
            return self.answer_keep(token, false, window, cx);
        }
        if self.dialog.is_open() {
            self.close_dialog();
            self.clear_secrets(cx);
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    /// Shows `note` on a chip above the gesture zone for a moment.
    fn note(&mut self, note: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice_seq = self.notice_seq.wrapping_add(1);
        let seq = self.notice_seq;
        self.notice.show(say(note), &self.look);
        self._notice_timer = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(motion::NOTICE))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.notice_seq == seq {
                    view.notice.dismiss(&view.look);
                    cx.notify();
                }
            });
        });
        cx.notify();
    }

    /// Follows the keyboard to its new height, over the shell's motion there.
    fn keyboard_moved(
        &mut self,
        inset: KeyboardInset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The user put the keyboard away, by dragging it down or with Back:
        // the field it typed into lets go of the focus, so a tap brings it back.
        if inset.height == px(0.) && self.keyboard.to > 0.0 {
            window.focus(&self.focus_handle, cx);
        }
        self.keyboard = Keyboard {
            from: self.keyboard.height(Instant::now()),
            to: f32::from(inset.height),
            motion: self.look.tween(inset.duration.as_millis() as u64),
        };
        cx.notify();
    }
}
