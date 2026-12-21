//! What Settings follows: Denial's look and settings, Wi-Fi, the modem,
//! the display, power and Bluetooth, and the work each screen starts and
//! stops as it shows and leaves.

use super::*;

impl Settings {
    /// Takes Denial's look afresh whenever its settings change.
    pub(super) async fn follow_settings(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let mut watch = match SettingsWatch::new() {
            Ok(watch) => watch,
            Err(error) => return eprintln!("settings: following Denial's settings: {error}"),
        };
        loop {
            if let Err(error) = watch.changed().await {
                return eprintln!("settings: following Denial's settings: {error}");
            }
            let look = cx.background_spawn(async { Look::load() }).await;
            let taken = this.update(cx, |view, cx| view.take_look(look, cx));
            if taken.is_err() {
                return;
            }
        }
    }

    pub(super) fn take_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.font = gpui::font(look.font_family(&cx.text_system().all_font_names()));
        for input in [
            &self.search,
            &self.password,
            &self.hidden_name,
            &self.environment_search,
            &self.environment_name,
            &self.environment_value,
            &self.pin,
            &self.code_field,
            &self.name_field,
            &self.finger_field,
            &self.clock_field,
            &self.output_field,
            &self.wallhaven_field,
            &self.country_field,
            &self.city_field,
            &self.push_server_field,
            &self.push_auth_field,
            &self.layout_field,
            &self.input.layouts,
            &self.input.options,
        ] {
            input.update(cx, |input, cx| input.restyle(&look, cx));
        }
        self.look = look;
        cx.notify();
    }

    /// Follows the Wi-Fi manager for as long as the window lives.
    pub(super) async fn follow_wifi(this: WeakEntity<Self>, cx: &mut AsyncApp) {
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
    pub(super) async fn follow_mobile(this: WeakEntity<Self>, cx: &mut AsyncApp) {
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

    pub(super) async fn follow_display(this: WeakEntity<Self>, cx: &mut AsyncApp) {
        let Ok(link) = this.update(cx, |view, _| view.denial.link.clone()) else {
            return;
        };
        let (updates, received) = async_channel::unbounded();
        let _follow = cx.background_spawn(denial::follow(link, updates));
        while let Ok(document) = received.recv().await {
            let taken = this.update(cx, |view, cx| {
                view.denial.document = document;
                view.denial.read = true;
                if view.screen == Screen::Wallpapers && view.wallpapers.lock_screen {
                    view.read_lock_wallpaper(cx);
                }
                cx.notify();
            });
            if taken.is_err() {
                return;
            }
        }
    }

    pub(super) async fn follow_power(this: WeakEntity<Self>, cx: &mut AsyncApp) {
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
    pub(super) async fn follow_bluetooth(this: WeakEntity<Self>, cx: &mut gpui::AsyncWindowContext) {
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

    /// Scans for networks while a Wi-Fi screen is shown, and looks for
    /// Bluetooth devices while a Bluetooth one is; each stops after.
    pub(super) fn follow_screen(&mut self, cx: &mut Context<Self>) {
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
        self.follow_developer(cx);
        self.follow_profile(cx);
        self.follow_shortcuts(cx);
        self.follow_volume(cx);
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
        if self.screen.is_page("about") {
            self.read_about(cx);
        }
        if self.screen.is_page("style") {
            self.wallpapers.current = wallpaper::current(None);
            self.read_cursors(cx);
        }
        if self.screen.is_page("monitor") {
            self.read_monitor_wallpaper();
            self.read_densities();
        }
        if self.screen.is_page("android") {
            self.read_densities();
        }
        self.follow_wallpaper_status(cx);
        match self.screen {
            Screen::Wallpapers => self.read_wallpapers(None, cx),
            Screen::MonitorWallpapers => {
                let output = self.monitor.as_ref().map(|monitor| monitor.name.clone());
                self.read_wallpapers(output, cx)
            }
            _ => {}
        }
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
    pub(super) fn follow_panel(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn follow_scanning(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn follow_looking(&mut self, cx: &mut Context<Self>) {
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

}
