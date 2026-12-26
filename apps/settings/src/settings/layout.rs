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

    pub(super) fn drawn_parts(
        &self,
        screen: &Screen,
        layer: Layer,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        screen.draw(|| self.screen_parts(screen, layer, width, cx))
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

    /// [`Self::marked`] for a `pane` that says itself how high it is, how far
    /// it scrolls and where it is, upwards.
    pub(super) fn marked_at(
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
}
