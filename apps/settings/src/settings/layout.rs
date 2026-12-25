//! How the screens are laid out in the window, as `plan` decides from its
//! size: one at a time, a page under its bar with Back, or the list beside
//! the page; the menu and dialogs over them, the Apply button and the
//! render itself.

use super::*;

impl Settings {
    pub(super) fn animating(&self, now: Instant) -> bool {
        self.arrival.running(now)
            || self.dialog.running(now)
            || self.notice.running(now)
            || self.theme_changing(now)
            || self.keyboard.motion.running(now)
            || self.wallpapers.target_enter.running(now)
            || self.wallpapers.tab_enter.running(now)
            || self.welcome.as_ref().is_some_and(|w| w.animating(now))
    }

    /// How far the screen is dimmed behind a dialog or a menu, 0 to 1.
    pub(super) fn dim(&self, now: Instant) -> f32 {
        self.dialog.progress(now)
    }

    /// Part `index` of a screen: where it is while the window launches.
    pub(super) fn item_motion(&self, _layer: Layer, index: usize, now: Instant) -> Motion {
        self.arrival.item(index, now)
    }

    /// What lies over the window while a dialog or a menu is up: black at
    /// the theme's dim, except under a pointer's menu, which dims nothing.
    /// It takes the touches around them, so a tap that closes them never
    /// also moves the slider or presses the row under the finger.
    pub(super) fn scrim(&self, now: Instant, cx: &mut Context<Self>) -> Option<Div> {
        self.dialog.shown()?;
        let menu = self.dialog_is_menu();
        let alpha = if menu && !self.touch() {
            0.0
        } else {
            self.theme().timing.dim_alpha * self.dim(now)
        };
        Some(
            modal_layer(alpha).child(
                div()
                    .id("dialog-dim")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))),
            ),
        )
    }

    /// Padding under a screen's last island: clear of the gesture zone, or
    /// of the keyboard while it is up.
    pub(super) fn list_bottom(&self, now: Instant) -> f32 {
        content_bottom(self.keyboard.height(now), 0.0, 0.0)
    }

    pub(super) fn drawn_parts(
        &self,
        screen: &Screen,
        layer: Layer,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        screen.draw(|| self.screen_parts(screen, layer, width, cx))
    }

    fn screen_parts(
        &self,
        screen: &Screen,
        layer: Layer,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        match screen {
            Screen::Home => self.home(None, layer, cx),
            Screen::Page(page) => match page.content {
                Content::Settings(sections) if page.id == "sound" => {
                    let mut parts = self.page(sections, layer, cx);
                    parts
                        .push(self.heading_row("Application audio", self.audio_actions(layer, cx)));
                    parts.push(self.application_audio(layer, cx));
                    parts
                }
                Content::Settings(sections) if page.id == "layout" => {
                    let mut parts = self.system_bar_displays(layer, cx);
                    parts.extend(self.page(sections, layer, cx));
                    parts
                }
                Content::Settings(sections) if page.id == "power" => {
                    let mut parts = self.charging_link(false, layer, cx);
                    parts.extend(self.page(sections, layer, cx));
                    parts
                }
                Content::Settings(sections) if page.id == "security" => {
                    let mut parts = self.encryption_islands(layer, cx);
                    parts.extend(self.page(sections, layer, cx));
                    parts
                }
                Content::Settings(sections) if page.id == "remote-control" => {
                    let mut parts = self.page(sections, layer, cx);
                    parts.extend(self.remote_control_apps(layer, cx));
                    parts
                }
                Content::Settings(sections) => self.page(sections, layer, cx),
                Content::Wifi => self.wifi_page(layer, cx),
                Content::Mobile => self.mobile_page(layer, cx),
                Content::Location => self.location_page(layer, cx),
                Content::Bluetooth => self.bluetooth_page(layer, cx),
                Content::Battery => self.battery_page(layer, cx),
                Content::Lights => self.lights_page(layer, cx),
                Content::Color => self.color_page(layer, cx),
                Content::Display => self.display_page(layer, cx),
                Content::OutputConfiguration => {
                    let mut parts = self.output_modes_page(width, layer, cx);
                    parts.extend(self.input_deck_page(layer, cx));
                    parts
                }
                Content::Input => self.input_page(layer, cx),
                Content::Permissions => self.permissions_page(layer, cx),
                Content::Plugins => self.plugins_page(layer, cx),
                Content::AiProviders => self.ai_page(layer, cx),
                Content::Developer => self.developer_page(layer, cx),
                Content::Profile => self.profile_page(layer, cx),
                Content::Environment => self.environment_page(width, layer, cx),
                Content::Shortcuts => self.shortcuts_page(layer, cx),
                Content::About => self.about_page(layer, cx),
                Content::AboutDenial => self.about_denial_page(width, layer, cx),
                Content::Storage => self.storage_page(),
                Content::Apps(sections) => self.apps_page(sections, layer, cx),
                Content::Android(sections) => self.android_page(sections, layer, cx),
                Content::Monitor(sections) => self.monitor_page(sections, layer, cx),
                Content::Hidden(_) | Content::Unavailable => Vec::new(),
            },
            Screen::SavedNetworks => self.saved_networks(layer, cx),
            Screen::Network { id, .. } => self.network(id, layer, cx),
            Screen::Device { path } => self.device_screen(path, layer, cx),
            // Virtual lists, which `list_item` draws.
            Screen::Wallpapers
            | Screen::PlaceWallpaper { .. }
            | Screen::MonitorWallpapers
            | Screen::Slot(_)
            | Screen::Tones(_) => Vec::new(),
            Screen::AlwaysOn { .. } => self.always_on_screen(layer, cx),
            Screen::Fingers => {
                let parts = self.fingers_screen(layer, cx).into_iter();
                parts.map(|part| trusted(&self.look, cx, part)).collect()
            }
            Screen::Zones => self.zones_screen(layer, cx),
            Screen::Countries => self.countries_screen(false, layer, cx),
            Screen::WeatherCountries => self.countries_screen(true, layer, cx),
            Screen::PushApps => self.push_apps_screen(layer, cx),
            Screen::SuggestionLanguages => self.suggestion_languages_screen(layer, cx),
            Screen::KeyboardLayouts => self.keyboard_layouts_screen(layer, cx),
            Screen::AndroidApp { package } => self.android_app_screen(package, layer, cx),
            Screen::App { id } => self.app_screen(id, layer, cx),
            Screen::PluginOptions { page, part } => {
                self.plugin_options_screen(page, part.as_deref(), layer, cx)
            }
            Screen::Charging { from_battery } => self.charging_screen(*from_battery, layer, cx),
            // A virtual list of its own: `themes_pane`, `themes_wide`.
            Screen::Themes => Vec::new(),
            Screen::Ai(ai) => self.ai_screen(ai, layer, cx),
            Screen::Keyring => self.keyring_screen(layer, cx),
            Screen::DataUsage => self.data_usage_screen(layer, width, cx),
            Screen::SpeechModels => self.speech_models_screen(layer, cx),
            Screen::SpeechModel { id } => self.speech_model_screen(id, layer, cx),
        }
    }

    /// One screen: its islands, scrolling from the top group's upper edge to
    /// the window's lower one, under the group, the gesture zone and the
    /// keyboard, and its bottom zone; `width` wide, moved as a push has it.
    pub(super) fn layer(
        &mut self,
        screen: &Screen,
        layer: Layer,
        width: f32,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (shift, opacity) = self.arrival.shift(layer, now);
        let content = match self.listed(screen) {
            Some(count) => {
                let ends = (self.content_top(screen), self.list_bottom(now));
                div()
                    .id(screen.key())
                    .size_full()
                    .opacity(self.item_motion(layer, 0, now).opacity)
                    .child(self.list(screen, count, layer, width, ends, cx))
            }
            None if *screen == Screen::Themes => div()
                .id(screen.key())
                .size_full()
                .child(self.themes_pane(layer, now, cx)),
            None => self.column(screen, layer, width, now, cx),
        };
        let mut layer_div = div()
            .id(match layer {
                Layer::Shown => "shown",
                Layer::Leaving => "leaving",
            })
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(shift * width))
            .w(px(width))
            .opacity(opacity)
            .bg(backing(&self.look))
            .child(div().absolute().inset_0().child(content));
        if layer.live() {
            layer_div = layer_div
                .children(self.scrim(now, cx).filter(|_| !self.dialog_is_menu()))
                .child(self.bottom_zone(bottom_inset(self.keyboard.height(now)), now, cx))
                .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx)));
        }
        layer_div.into_any_element()
    }

    /// The islands of `screen`, all of them, in a column that scrolls.
    fn column(
        &mut self,
        screen: &Screen,
        layer: Layer,
        width: f32,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let scroll = self.scroll(screen);
        let parts = self.drawn_parts(screen, layer, width, cx);
        let sliding = self.arrival.gone(now).is_some();
        let this = cx.entity().downgrade();
        div()
            .cull_offscreen()
            // A scroll shows the last frame moved, translating both the list
            // and the top group without re-rendering. Skip during slide
            // transitions and on the leaving layer, which are not scrolling and
            // do not need the replay margin.
            .when(layer.live() && !sliding, |div| {
                div.replay_scroll(move |_, _, cx| {
                    this.update(cx, |this, _| {
                        this.follow_scroll();
                        false
                    })
                    .unwrap_or(true)
                })
            })
            .id(screen.key())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .px(px(self.plan.edge))
            .pt(px(self.content_top(screen)))
            .pb(px(self.list_bottom(now)))
            .child(
                // In a window wider than the page, the page sits in its
                // middle.
                div()
                    .w_full()
                    .max_w(px(self.plan.content))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(px(self.gap()))
                    .children(parts.into_iter().enumerate().map(|(ix, part)| {
                        parts::place(part, self.item_motion(layer, ix, now))
                    })),
            )
    }

    /// What sits on the gesture zone, or rides on the keyboard while it is
    /// up: a dialog, and a notice chip above it.
    pub(super) fn bottom_zone(&self, inset: f32, now: Instant, cx: &mut Context<Self>) -> Div {
        let notice = self.notice.value().map(|note| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(gpui::relative(1.))
                .pb(px((self.gap() - self.notice.offset(now)).max(0.0)))
                .flex()
                .justify_center()
                .opacity(self.notice.progress(now))
                .child(chip(&self.look).child(note.clone()))
        });
        let zone = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .children(notice);
        match self.dialog.shown() {
            // A menu opens at its row, over the whole window.
            Some(_) if self.dialog_is_menu() => zone,
            // On the window's edge, the whole width.
            Some(dialog) => zone.child(self.dialog_sheet(dialog, self.dialog.progress(now), inset, cx)),
            None => zone
                .px(px(self.plan.edge))
                .pb(px(inset))
                .children(self.apply_button(cx)),
        }
    }

    /// The button in the window's bottom corner while the shown page holds
    /// changes that are not carried out yet: it is there only then, so it
    /// is seen arriving. Faint while they cannot be carried out; away
    /// under a dialog.
    pub(super) fn apply_button(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.dialog.is_visible() {
            return None;
        }
        let (live, displays) = if self.screen.is_page("displays") {
            (self.output_changes()?, true)
        } else if self.screen.is_page("input") {
            (self.keyboard_changes(cx)?, false)
        } else {
            return None;
        };
        // Carrying changes out is an action, not a state that is on: the
        // control tier and the ink, lifted as what floats is.
        let height = self.m(self.theme().sizes.target);
        let button = div()
            .id("apply-changes")
            .flex_none()
            .min_h(px(height))
            .px(px(self.row_pad()))
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_control)))
            .rounded(px(height / 2.0))
            .bg(control(&self.look).bare())
            .text_color(control(&self.look).ink())
            .shadow(shadow(&self.look))
            .text_size(px(self.title_size()))
            .font_weight(self.medium())
            .child(icon(Icon::Read, px(self.icon_size()), control(&self.look).ink()))
            .child(say("Apply"));
        let button = if live {
            self.tappable_control(button, cx, move |this, window, cx| {
                if displays {
                    this.apply_output_modes(cx);
                } else {
                    window.focus(&this.focus_handle, cx);
                    this.apply_keyboard(false, cx);
                }
            })
        } else {
            button.opacity(self.theme().states.disabled)
        };
        Some(
            div()
                .absolute()
                .right(px(self.plan.edge))
                .bottom(gpui::relative(1.))
                .pb(px(self.gap()))
                .child(self.appearing("apply-changes-shown", div().child(button))),
        )
    }

    /// The bar over a screen: Back and its name, on the window's ground,
    /// the leaving screen's moving with it during a push. Home has none:
    /// its title and search scroll with its list.
    pub(super) fn top_group(&self, width: f32, now: Instant, cx: &mut Context<Self>) -> Div {
        let contents = |screen: &Screen, layer: Layer, cx: &mut Context<Self>| {
            let (shift, opacity) = self.arrival.shift(layer, now);
            (*screen != Screen::Home).then(|| {
                div()
                    .id(match layer {
                        Layer::Shown => "shown-top",
                        Layer::Leaving => "leaving-top",
                    })
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(shift * width))
                    .w(px(width))
                    .opacity(opacity * self.arrival.group(now))
                    .bg(backing(&self.look))
                    .child(self.drawn_top(screen, layer, true, cx))
            })
        };
        let leaving = self
            .arrival
            .leaving
            .as_ref()
            .filter(|_| self.arrival.gone(now).is_some())
            .and_then(|screen| contents(screen, Layer::Leaving, cx));
        let shown = contents(&self.screen, Layer::Shown, cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(self.m(self.theme().sizes.bar)))
            .overflow_hidden()
            .children(leaving)
            .children(shown)
    }

    /// From a screen's top to its first part: under its bar, or at Home,
    /// the page's edge.
    pub(super) fn content_top(&self, screen: &Screen) -> f32 {
        if *screen == Screen::Home {
            self.m(self.theme().space.page_top)
        } else {
            self.m(self.theme().sizes.bar) + self.m(self.theme().space.page_top)
        }
    }

    /// What the bar holds on `screen`.
    pub(super) fn drawn_top(
        &self,
        screen: &Screen,
        layer: Layer,
        show_back: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        screen.draw(|| self.top_contents(screen, layer, show_back, cx))
    }

    fn top_contents(
        &self,
        screen: &Screen,
        layer: Layer,
        show_back: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let title: SharedString = match screen {
            Screen::Home => return self.home_top(layer, cx),
            Screen::Page(page) => page.title.into(),
            Screen::SavedNetworks => "Saved networks".into(),
            Screen::Network { id, .. } => self
                .wifi
                .state
                .saved(id)
                .map(|saved| saved.name.clone().into())
                .unwrap_or_default(),
            Screen::Device { path } => self
                .bluetooth
                .state
                .device(path)
                .map(|device| device.name.clone().into())
                .unwrap_or_default(),
            Screen::Wallpapers => "Wallpaper".into(),
            Screen::PlaceWallpaper { lock: false } => "Home screen".into(),
            Screen::PlaceWallpaper { lock: true } => "Lock screen".into(),
            Screen::MonitorWallpapers => "Monitor wallpaper".into(),
            Screen::AlwaysOn { .. } => "Always-on display".into(),
            Screen::Slot(slot) => slot.title().into(),
            Screen::Tones(kind) => kind.title().into(),
            Screen::Fingers => "Fingerprint".into(),
            Screen::Zones => "Time zone".into(),
            Screen::Countries => "Country or region".into(),
            Screen::WeatherCountries => "Country".into(),
            Screen::PushApps => "Registered apps".into(),
            Screen::SuggestionLanguages => "Suggestion languages".into(),
            Screen::KeyboardLayouts => "Keyboard layouts".into(),
            Screen::Charging { .. } => "Battery and charging".into(),
            Screen::Themes => "Theme".into(),
            Screen::PluginOptions { page, part } => self.plugin_page_title(page, part.as_deref()),
            Screen::AndroidApp { package } => self
                .android_app(package)
                .map(|app| app.name.clone().into())
                .unwrap_or_default(),
            Screen::App { id } => self.app_title(id),
            Screen::Ai(ai) => self.ai_title(ai),
            Screen::Keyring => "Keyring".into(),
            Screen::DataUsage => "Data usage".into(),
            Screen::SpeechModels => "Speech models".into(),
            Screen::SpeechModel { id } => self.speech_model_title(id),
        };
        let action = match screen {
            Screen::Ai(ai) => self.ai_top_action(ai, layer, cx),
            Screen::DataUsage => self.usage_top_action(layer, cx),
            _ => None,
        };
        self.top_row()
            .when(show_back, |row| row.child(self.back_button(layer, cx)))
            .child(self.title(title))
            .children(action)
    }

    /// The sidebar selection stays on the parent page while a subpage is open.
    pub(super) fn selected_page(&self) -> Option<&'static str> {
        let mut screen = self.screen.clone();
        loop {
            match screen {
                Screen::Home => return None,
                Screen::Page(page) => return Some(page.id),
                _ => screen = Self::parent(&screen),
            }
        }
    }

    /// A pane's scrolling column: `side` from its sides, `top` from its
    /// top, its parts a group's gap apart.
    pub(super) fn wide_scroll(
        &self,
        id: &'static str,
        scroll: &ScrollHandle,
        (side, top, bottom): (f32, f32, f32),
    ) -> Stateful<Div> {
        div()
            .cull_offscreen()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .flex()
            .flex_col()
            .gap(px(self.gap()))
            .px(px(side))
            .pt(px(top))
            .pb(px(bottom))
    }

    /// `pane`, a column that scrolls, and at its right a thin bar that says
    /// how far, shown while the pointer is over the pane. No bar when all
    /// of the column fits.
    pub(super) fn marked(
        &self,
        group: &'static str,
        scroll: &ScrollHandle,
        pane: Stateful<Div>,
    ) -> Div {
        let (view, over) = (scroll.bounds().size.height, scroll.max_offset().y);
        self.marked_at(group, (view, over, scroll.offset().y), pane)
    }

    /// [`Self::marked`] for a `pane` that says itself how high it is, how far
    /// it scrolls and where it is, upwards.
    fn marked_at(
        &self,
        group: &'static str,
        (view, over, at): (gpui::Pixels, gpui::Pixels, gpui::Pixels),
        pane: impl IntoElement,
    ) -> Div {
        const WIDTH: f32 = 3.0;
        const EDGE: f32 = 2.0;
        const SHORTEST: f32 = 32.0;
        // As the pane was last laid out: a frame behind at most.
        let view = f32::from(view) - 2.0 * EDGE;
        let over = f32::from(over);
        let mark = (view > SHORTEST && over > 0.0).then(|| {
            let length = (view * view / (view + over)).max(SHORTEST);
            let through = (-f32::from(at) / over).clamp(0.0, 1.0);
            let shade = color(self.look.palette.foreground, 0.35);
            div()
                .absolute()
                .right(px(EDGE))
                .top(px(EDGE + through * (view - length)))
                .w(px(WIDTH))
                .h(px(length))
                .rounded_full()
                .group_hover(group, move |mark| mark.bg(shade))
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .group(group)
            .child(pane)
            .children(mark)
    }

    pub(super) fn wide_layout(&mut self, width: f32, now: Instant, cx: &mut Context<Self>) -> Div {
        // The page that leaves shows a moment longer, fading; then the one
        // that arrives rises in.
        let (screen, layer, fade) = match (self.arrival.fading(now), &self.arrival.leaving) {
            (Some(fade), Some(leaving)) => (leaving.clone(), Layer::Leaving, fade),
            _ => (self.screen.clone(), Layer::Shown, 1.0),
        };
        let home_scroll = self.scroll(&Screen::Home);
        let selected = self.selected_page();
        let plan = self.plan;
        let edge = plan.edge;
        let bottom = self.gap() + self.keyboard.height(now);
        let page_width = plan.content;
        // Under a pointer the list's rows stand on the ground, half the
        // edge in, so their highlights line up with the search field.
        let list_side = if self.touch() { edge } else { edge / 2.0 };

        let sidebar = div()
            .w(px(plan.list))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .px(px(list_side))
                    .pt(px(edge))
                    .child(self.home_top(Layer::Shown, cx)),
            )
            .child(
                self.marked(
                    "list-pane",
                    &home_scroll,
                    self.wide_scroll("sidebar-pages", &home_scroll, (list_side, 0.0, bottom))
                        .children(
                            self.home(selected, Layer::Shown, cx)
                                .into_iter()
                                .enumerate()
                                // Only launch moves the list's islands.
                                .map(|(ix, part)| parts::place(part, self.arrival.item(ix, now))),
                        ),
                ),
            );

        let detail = div()
            .id("settings-detail")
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .overflow_hidden();
        let detail = if screen == Screen::Home {
            detail.child(div().p(px(edge)).child(self.notice_row("Select a setting")))
        } else if screen == Screen::Themes {
            let list = self.themes_wide(bottom, layer, cx);
            let state = &self.themes.list.state;
            let at = (
                state.viewport_bounds().size.height,
                state.max_offset_for_scrollbar().y,
                state.scroll_px_offset_for_scrollbar().y,
            );
            let motion = if layer.live() {
                self.arrival.rising(0, now)
            } else {
                Motion {
                    opacity: 1.0,
                    offset: 0.0,
                }
            };
            let list = parts::place(list, motion).flex_1().min_h_0();
            detail.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .opacity(fade)
                    .child(self.marked_at("page-pane", at, list)),
            )
        } else {
            // A page is named by its row of the list, so it starts at the
            // top. What a page opens has no row: it keeps its name, and
            // the way back.
            let opened = !matches!(screen, Screen::Page(_));
            let header = opened.then(|| {
                div()
                    .flex_none()
                    .h(px(self.m(self.theme().sizes.bar)))
                    .mx(px(-edge))
                    .child(self.drawn_top(&screen, layer, true, cx))
            });
            let rising = |view: &Self, index| {
                if layer.live() {
                    view.arrival.rising(index, now)
                } else {
                    Motion {
                        opacity: 1.0,
                        offset: 0.0,
                    }
                }
            };
            let pane = if let Some(count) = self.listed(&screen) {
                // The list pads its items by the screen edge, which the
                // column has already: it reaches past it by as much.
                let inside = page_width.min(width - plan.list - 2.0 * edge);
                let full = inside + 2.0 * CONTENT_EDGE;
                let list = self.list(&screen, count, layer, full, (edge, bottom), cx);
                div()
                    .size_full()
                    .px(px(edge))
                    .flex()
                    .flex_col()
                    .children(header.map(|header| {
                        parts::place(header, rising(self, 0))
                            .flex_none()
                            .w_full()
                            .max_w(px(page_width))
                            .mx_auto()
                    }))
                    .child(
                        div().flex_1().min_h_0().w(px(inside)).mx_auto().child(
                            parts::place(list, rising(self, 1))
                                .h_full()
                                .mx(px(-CONTENT_EDGE)),
                        ),
                    )
            } else {
                let scroll = self.scroll(&screen);
                let parts = self.drawn_parts(&screen, layer, page_width, cx);
                self.marked(
                    "page-pane",
                    &scroll,
                    self.wide_scroll(
                        screen.key(),
                        &scroll,
                        (edge, if opened { 0.0 } else { edge }, bottom),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px(page_width))
                            // In a pane wider than the page, the page sits
                            // in its middle.
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap(px(self.gap()))
                            .children(header.map(|header| parts::place(header, rising(self, 0))))
                            .children(
                                parts
                                    .into_iter()
                                    .enumerate()
                                    .map(|(ix, part)| parts::place(part, rising(self, ix + 1))),
                            ),
                    ),
                )
            };
            detail.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .opacity(fade)
                    .child(pane),
            )
        };
        let scrim = self.scrim(now, cx).filter(|_| !self.dialog_is_menu());
        div()
            .size_full()
            .relative()
            .flex()
            .child(sidebar)
            .child(detail.on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))))
            .children(scrim)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .left(px(plan.list))
                    .child(self.bottom_zone(bottom, now, cx)),
            )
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
        self.dialog.tick(now);
        self.notice.tick(now);
        self.wallpapers.target_enter.tick(now);
        self.wallpapers.tab_enter.tick(now);
        if let Some(welcome) = &mut self.welcome {
            welcome.tick(now);
        }
        if self.animating(now) {
            window.request_animation_frame();
        }
        self.settle_focus(window, cx);
        let root = self.render_root(window, now, cx);
        // While a theme changes, the contents fade and the ground stays.
        let root = match self.theme_fade(now) {
            Some(shown) => div()
                .size_full()
                .bg(backing(&self.look))
                .child(root.bg(gpui::transparent_black()).opacity(shown)),
            None => root,
        };
        if self.appeared.borrow_mut().finish_render() {
            window.request_animation_frame();
        }
        root
    }
}

/// Ids `appearing` built in this render and in the ones before it.
#[derive(Default)]
pub(super) struct Appeared {
    pub(super) since: HashMap<gpui::ElementId, Instant>,
    pub(super) built: HashSet<gpui::ElementId>,
    pub(super) fading: bool,
}

impl Appeared {
    /// How long ago `id` was first built, counting this render.
    pub(super) fn age(&mut self, id: gpui::ElementId, now: Instant) -> Duration {
        let since = *self.since.entry(id.clone()).or_insert(now);
        self.built.insert(id);
        now.saturating_duration_since(since)
    }

    /// Forgets the ids this render did not build; true while one fades.
    pub(super) fn finish_render(&mut self) -> bool {
        let built = std::mem::take(&mut self.built);
        self.since.retain(|id, _| built.contains(id));
        std::mem::take(&mut self.fading)
    }
}

impl Settings {
    pub(super) fn render_root(
        &mut self,
        window: &mut Window,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        self.plan = plan::plan(
            width,
            f32::from(viewport.height),
            self.device_input,
            self.theme(),
        );
        self.wide = self.plan.two_panes;
        let root = div()
            .size_full()
            .relative()
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::back))
            .on_key_down(cx.listener(Self::theme_keys))
            .bg(backing(&self.look))
            .font(self.font.clone())
            .text_color(solid(self.look.palette.foreground));
        if self.welcome.is_some() {
            return root.child(self.welcome_layout(width, now, cx));
        }
        if self.wide {
            return root
                .child(self.wide_layout(width, now, cx))
                .children(self.menu_layer(now, cx))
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
            .children(self.menu_layer(now, cx))
            .children(self.sensor_ring(viewport))
    }
}
