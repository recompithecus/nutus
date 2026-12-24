//! A choice's options in a floating panel at its row: the picked option
//! under the finger (a check, or for colours a dot and the check at the
//! end), the rest above and below it, the panel kept inside the window. It
//! replaces the dialog on the window's edge for every pick.

use denial_look_gpui::{Icon, color, icon, say, solid, trusted};
use gpui::{
    BoxShadow, Context, Div, SharedString, Stateful, div, linear_color_stop, linear_gradient,
    point, prelude::*, px,
};
use std::time::Instant;

use super::kit::ROW;
use super::{Dialog, Settings};

/// What a menu lists: each option's words, and a colour's dot.
struct Options<'a> {
    title: &'a SharedString,
    names: Vec<&'a SharedString>,
    dots: Option<Vec<u32>>,
    picked: usize,
}

/// The least width of a menu, in the shell's logical pixels: a touch menu,
/// then a pointer's.
const LEAST: denial_look::Metric = denial_look::Metric::shell(260.0, 180.0);

impl Settings {
    /// Whether the dialog up is a pick, shown as a menu at its row.
    pub(super) fn dialog_is_menu(&self) -> bool {
        matches!(
            self.dialog.shown(),
            Some(Dialog::Pick { .. } | Dialog::PickColour { .. })
        )
    }

    fn menu_options(&self) -> Option<Options<'_>> {
        match self.dialog.shown() {
            Some(Dialog::Pick {
                title,
                options,
                picked,
                ..
            }) => Some(Options {
                title,
                names: options.iter().collect(),
                dots: None,
                picked: *picked,
            }),
            Some(Dialog::PickColour {
                title,
                options,
                picked,
                ..
            }) => Some(Options {
                title,
                names: options.iter().map(|(name, _)| name).collect(),
                dots: Some(options.iter().map(|(_, rgb)| *rgb).collect()),
                picked: *picked,
            }),
            _ => None,
        }
    }

    /// The scrim and the menu over the window, while a pick is up.
    pub(super) fn menu_layer(&self, now: Instant, cx: &mut Context<Self>) -> Option<Div> {
        self.screen.draw(|| self.menu_over(now, cx))
    }

    fn menu_over(&self, now: Instant, cx: &mut Context<Self>) -> Option<Div> {
        let options = self.menu_options()?;
        let appear = self.dialog.progress(now);
        let space = &self.theme().space;
        let option = self.m(self.theme().sizes.option);
        let pad = self.m(space.panel_pad);
        let inset = self.row_pad();
        let glyph = self.icon_size();
        let gap = self.row_gap();
        // As wide as its longest option, never narrower than its least.
        let longest = options
            .names
            .iter()
            .map(|name| say((*name).clone()).chars().count())
            .max()
            .unwrap_or(0) as f32;
        let words = longest * self.title_size() * super::kit::GLYPH_SHARE;
        let dots = options.dots.is_some();
        let (window_w, window_h) = (
            self.window_pixels.0 as f32 / self.scale,
            self.window_pixels.1 as f32 / self.scale,
        );
        let edge = self.plan.edge;
        let wide = 2.0 * inset + glyph + gap + words + if dots { glyph + gap } else { 0.0 };
        let width = wide
            .max(self.m(self.theme().spec(LEAST)))
            .min(window_w - 2.0 * edge);
        let count = options.names.len() as f32;
        let height = (count * option + 2.0 * pad).min(window_h - 2.0 * edge);
        // The picked option under the finger; the panel inside the window.
        let tap = self.last_tap;
        let y = f32::from(tap.y) - pad - options.picked as f32 * option - option / 2.0;
        let y = y.clamp(edge, (window_h - edge - height).max(edge));
        // Its right edge on the page's: where the row's value ends.
        let page_left = if self.plan.two_panes {
            self.plan.list
        } else {
            0.0
        };
        let right = page_left + (self.plan.pane + self.plan.content) / 2.0;
        let x = (right - width).clamp(edge, (window_w - edge - width).max(edge));
        let panel = self
            .menu_panel(&options, (option, pad, inset, glyph, gap), cx)
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(width))
            .h(px(height))
            .opacity(appear);
        Some(
            div()
                .absolute()
                .inset_0()
                .children(self.scrim(now, cx))
                .child(panel),
        )
    }

    /// The panel: the floating fill, its hairline and shadow, the options.
    fn menu_panel(
        &self,
        options: &Options,
        (option, pad, inset, glyph, gap): (f32, f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let palette = &self.look.palette;
        let floating = &self.theme().elevation.floating;
        let shadow = BoxShadow {
            color: color(0x000000, floating.alpha),
            offset: point(px(0.), px(self.m(floating.offset))),
            blur_radius: px(self.m(floating.blur)),
            spread_radius: px(0.),
            inset: false,
        };
        let rows = options.names.iter().enumerate().map(|(ix, name)| {
            let on = ix == options.picked;
            let check =
                icon(Icon::Read, px(glyph), self.ink()).when(!on, |check| check.opacity(0.0));
            let row = div()
                .id(ix)
                .debug_selector(move || format!("option-{ix}"))
                .relative()
                .h(px(option))
                .flex()
                .items_center()
                .gap(px(gap))
                .px(px(inset))
                .group(ROW)
                .child(self.veil("veil"))
                .text_size(px(self.title_size()))
                .font_weight(self.medium());
            let row = match &options.dots {
                Some(dots) => row
                    .child(
                        div()
                            .flex_none()
                            .size(px(glyph))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(super::parts::dot(dots[ix], self.m(self.theme().sizes.dot))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(say((*name).clone())),
                    )
                    .child(check),
                None => row.child(check).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(say((*name).clone())),
                ),
            };
            row.cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.pick(ix, window, cx)
                }))
        });
        // A permission's answers are picked here too.
        trusted(&self.look, cx, div())
            .id("menu")
            .role(gpui::Role::ListBox)
            .aria_label(say(options.title.clone()))
            .occlude()
            .overflow_y_scroll()
            .py(px(pad))
            .rounded(px(self.group_corner()))
            .bg(linear_gradient(
                180.,
                linear_color_stop(solid(palette.canvas), 0.),
                linear_color_stop(solid(palette.panel), 1.),
            ))
            .border(px(self.theme().elevation.hairline))
            .border_color(self.hairline())
            .shadow(vec![shadow])
            .text_color(self.ink())
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(rows)
    }
}
