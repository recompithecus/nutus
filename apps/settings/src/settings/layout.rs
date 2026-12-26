//! How the screens are laid out in the window, as `plan` decides from its
//! size: one at a time, a page under its bar with Back, or the list beside
//! the page; the menu and dialogs over them, the Apply button and the
//! render itself.

use super::*;

impl Settings {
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

    /// From a screen's top to its first part: under its bar, or at Home,
    /// the page's edge.
    pub(super) fn content_top(&self, screen: &Screen) -> f32 {
        if *screen == Screen::Home {
            self.m(self.theme().space.page_top)
        } else {
            self.m(self.theme().sizes.bar) + self.m(self.theme().space.page_top)
        }
    }
}
