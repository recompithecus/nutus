//! Moving between screens: opening a page, Back, search, scroll
//! positions, dialogs and notes, and the keyboard's room.

use super::*;

impl Settings {
    /// Shows the page with id `id` when asked from outside, by
    /// `settings <page>` while Settings runs.
    pub fn show_page(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match Screen::named(id) {
            Some(screen) => self.open(screen, window, cx),
            None => eprintln!("settings: no page {id}"),
        }
    }

    pub(super) fn open(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        self.open_at(screen, false, window, cx);
    }

    /// Switches to `screen`: the shown one leaves as the new one arrives, in
    /// reverse when going `back`.
    pub(super) fn open_at(&mut self, screen: Screen, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if screen == self.screen {
            return;
        }
        self.dialog = None;
        self.sliding = None;
        let leaving = std::mem::replace(&mut self.screen, screen);
        if !back {
            self.scrolls.insert(self.screen.key(), ScrollHandle::new());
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

    /// The screen Back goes to from `screen`.
    pub(super) fn parent(screen: &Screen) -> Screen {
        let wifi = catalog::page("wifi").map_or(Screen::Home, Screen::Page);
        match screen {
            Screen::Network {
                from_saved: true, ..
            } => Screen::SavedNetworks,
            Screen::Network { .. } | Screen::SavedNetworks => wifi,
            Screen::Device { .. } => catalog::page("bluetooth").map_or(Screen::Home, Screen::Page),
            Screen::Wallpapers => catalog::page("style").map_or(Screen::Home, Screen::Page),
            Screen::MonitorWallpapers => {
                catalog::page("monitor").map_or(Screen::Home, Screen::Page)
            }
            Screen::Fingers => catalog::page("security").map_or(Screen::Home, Screen::Page),
            Screen::Zones | Screen::Countries | Screen::WeatherCountries => {
                catalog::page("time").map_or(Screen::Home, Screen::Page)
            }
            Screen::PushApps => {
                catalog::page("notifications").map_or(Screen::Home, Screen::Page)
            }
            Screen::SuggestionLanguages | Screen::KeyboardLayouts => {
                catalog::page("language").map_or(Screen::Home, Screen::Page)
            }
            Screen::AndroidApp { .. } => {
                catalog::page("android").map_or(Screen::Home, Screen::Page)
            }
            Screen::App { .. } => catalog::page("apps").map_or(Screen::Home, Screen::Page),
            Screen::PluginOptions { .. } => {
                catalog::page("plugins").map_or(Screen::Home, Screen::Page)
            }
            Screen::Charging { from_battery } => {
                catalog::page(if *from_battery { "battery" } else { "power" })
                    .map_or(Screen::Home, Screen::Page)
            }
            Screen::Page(page) => catalog::parent(page.id).map_or(Screen::Home, Screen::Page),
            Screen::Home => Screen::Home,
        }
    }

    /// Denial's Back gesture, Escape and the top group's back button: undoes
    /// the innermost state. A dialog closes; then search ends and its field
    /// clears; then a screen goes back to the one it came from; at home, the
    /// window closes.
    pub(super) fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.welcome.is_some() {
            self.welcome_back(cx);
        } else if self.dialog.is_some() {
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

    pub(super) fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = true;
        self.top_away = ScrollAway::shown(self.scrolled(&Screen::Home).unwrap_or(0.0));
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.search.update(cx, |search, cx| search.clear(cx));
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// The scroll position of `screen`, made when first asked for.
    pub(super) fn scroll(&mut self, screen: &Screen) -> ScrollHandle {
        self.scrolls.entry(screen.key()).or_default().clone()
    }

    /// How far `screen` is scrolled, lp, once it has been drawn.
    pub(super) fn scrolled(&self, screen: &Screen) -> Option<f32> {
        self.scrolls
            .get(screen.key())
            .map(|scroll| -f32::from(scroll.offset().y))
    }

    /// Moves the top group with the home screen's scroll. It stays while
    /// searching, and on pages.
    pub(super) fn follow_scroll(&mut self) {
        match self.scrolled(&self.screen) {
            Some(offset) if self.screen == Screen::Home && !self.searching => {
                self.top_away.follow(offset, INSET + GROUP_HEIGHT);
            }
            offset => self.top_away = ScrollAway::shown(offset.unwrap_or(0.0)),
        }
        self.top_bar_offset
            .set_offset(gpui::point(px(0.), px(-self.top_away.away())));
    }

    pub(super) fn show(&mut self, dialog: Dialog, cx: &mut Context<Self>) {
        self.dialog = Some((dialog, self.look.tween(0)));
        cx.notify();
    }

    /// Closes the dialog, and the keyboard with it. A password or PIN typed
    /// in it goes too.
    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Closing a pairing question answers it: no.
        if matches!(self.dialog, Some((Dialog::Pairing { .. }, _))) {
            return self.answer_pairing(None, window, cx);
        }
        // Closing the refresh-rate question goes back to the old rate.
        if let Some((Dialog::Keep { token, .. }, _)) = self.dialog {
            return self.answer_keep(token, false, window, cx);
        }
        if self.dialog.take().is_some() {
            self.clear_secrets(cx);
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    /// Shows `note` on a chip above the gesture zone for a moment.
    pub(super) fn note(&mut self, note: impl Into<SharedString>, cx: &mut Context<Self>) {
        let hide = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(motion::NOTICE))
                .await;
            let _ = this.update(cx, |view, cx| {
                view.notice = None;
                cx.notify();
            });
        });
        self.notice = Some((say(note), self.look.tween(motion::CHIP_FADE), hide));
        cx.notify();
    }

    /// Follows the keyboard to its new height, over the shell's motion there.
    pub(super) fn keyboard_moved(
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
