//! What Settings can show (its screens) and how a screen comes and goes.

use super::*;


use denial_look_gpui::built_in_icons;

use super::ai::AiScreen;

impl Screen {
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
}
