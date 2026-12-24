//! The phone's picker is a drawer: a `modal_sheet` on a `modal_layer` that
//! fills the screen above the keyboard. The sheet rises from the bottom
//! edge once the request is in, and a finger on its grab handle (or on the
//! head's title) drags it; let go low or flung down, it leaves and the
//! picker cancels. A tap on the layer around it cancels too. An answer
//! waits for the sheet to leave, since the portal ends the dialog once it
//! has one.
//!
//! The shell reads two hints from the surface's namespace: it leaves the
//! entrance to the sheet (`own-entrance`, no fade of its own) and gives the
//! surface the whole screen, so the taps around the sheet are the picker's
//! (`fills-screen`); see denial `mobile_system_overlay_layer.dart`.

use std::time::Instant;

use denial_look::{INSET, mobile};
use denial_look_gpui::sheet::{Release, grab_handle, grip};
use denial_look_gpui::{modal_layer, modal_sheet};
use gpui::{
    AnyElement, Context, Div, Pixels, Size, Stateful, TouchDragEvent, TouchPhase, Window, canvas,
    prelude::*, px, size,
};
use serde_json::Value;

use super::{FileChooser, Phase};

/// The surface's namespace on the phone: the picker's id and the hints
/// Denial's shell reads after it.
pub const LAYER_NAMESPACE: &str = "dev.denial.FileChooser;own-entrance;fills-screen";

/// How wide GPUI makes a layer surface, on the screen, until Denial has
/// answered with its width.
const WIDTH_UNKNOWN: f32 = 1.0;

/// The surface's height in the window's units: the screen's, less `keyboard`,
/// where `display` is the screen's size and `width` the window's, which spans
/// it at `zoom`. Never under `least`: layer-shell takes a height of 0 for a
/// protocol error on this surface, which Denial answers by ending the
/// connection. None until Denial has said how wide the surface is: a height
/// worked out from the pixel before that is 0 on a landscape screen.
fn surface_height(
    display: Size<Pixels>,
    width: f32,
    zoom: f32,
    keyboard: f32,
    least: f32,
) -> Option<f32> {
    if display.width <= px(0.) || width * zoom <= WIDTH_UNKNOWN {
        return None;
    }
    let screen = f32::from(display.height) * width / f32::from(display.width);
    Some((screen - keyboard).max(least))
}

impl FileChooser {
    /// The surface's height: the screen above the keyboard while it is up.
    fn screen_height(&self, window: &Window, cx: &gpui::App) -> Option<f32> {
        surface_height(
            window.display(cx)?.bounds().size,
            f32::from(window.viewport_size().width),
            window.zoom(),
            f32::from(window.keyboard_inset().height),
            self.kit.row(),
        )
    }

    /// Above the sheet: the status strip and the space under it.
    fn sheet_top(&self) -> f32 {
        mobile::STATUS_STRIP + self.kit.m(self.kit.theme().space.label_above)
    }

    /// The sheet's height: the surface less what is above the sheet.
    pub(super) fn sheet_height(&self, window: &Window, cx: &gpui::App) -> Option<f32> {
        let screen = self.screen_height(window, cx)?;
        Some((screen - self.sheet_top()).max(self.kit.row() * 3.0))
    }

    /// Keeps the surface at the screen's height. Its width is left to Denial,
    /// always: until Denial first answers the window is one pixel wide, and
    /// GPUI keeps a width the app asked for.
    pub(super) fn fit_surface(&self, window: &Window, cx: &gpui::App) -> Option<AnyElement> {
        let height = self.screen_height(window, cx)?;
        let viewport = window.viewport_size();
        Some(
            canvas(
                move |_, window, _| {
                    if (f32::from(viewport.height) - height).abs() > 0.5 {
                        window.resize(size(px(0.), px(height)));
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .into_any_element(),
        )
    }

    /// How far the sheet travels between its place and under the edge: its
    /// height and its shadow.
    fn travel(sheet: f32) -> f32 {
        sheet + INSET
    }

    /// The layer around the sheet: a tap on it cancels the pick, whatever
    /// folder the picker is in.
    pub(super) fn outside(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        modal_layer(0.0)
            .id("outside")
            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
    }

    /// The sheet, `sheet` high, where its slide has it now, with its grab
    /// handle at the top.
    pub(super) fn sheet(&self, sheet: f32, now: Instant, cx: &mut Context<Self>) -> Stateful<Div> {
        let down = self.slide.down(now) * Self::travel(sheet);
        modal_sheet(&self.kit.look)
            .id("sheet")
            .bg(self.kit.panel())
            .absolute()
            .left_0()
            .right_0()
            .top(px(self.sheet_top() + down))
            .h(px(sheet))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(grab_handle(&self.kit.look).child(self.grip(cx)))
    }

    /// What a finger drags the sheet by.
    pub(super) fn grip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        grip(cx.entity().downgrade(), Self::drag_sheet)
    }

    fn drag_sheet(
        &mut self,
        event: &TouchDragEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let now = Instant::now();
        let y = f32::from(event.position.y);
        let travel = Self::travel(
            self.sheet_height(window, cx)
                .unwrap_or(f32::from(window.viewport_size().height)),
        );
        match event.phase {
            TouchPhase::Started => {
                if !matches!(self.phase, Phase::Asking(_)) || !self.slide.grab(y, now) {
                    return false;
                }
            }
            TouchPhase::Moved => self.slide.drag(y, travel, now),
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let flung = event.phase == TouchPhase::Ended;
                if self.slide.release(flung, &self.kit.look, now) == Release::Leaves {
                    self.cancel(cx);
                }
            }
        }
        cx.notify();
        true
    }

    /// Sends `message` once the sheet has left: the portal ends the dialog
    /// as soon as it has it.
    pub(super) fn send_after_leaving(&mut self, message: Value, cx: &mut Context<Self>) {
        self.slide.leave(&self.kit.look);
        let wait = self.slide.leaves_in(Instant::now());
        self.leaving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.send_now(&message, cx));
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 48.0;

    /// Simon's screens: the Galaxy Tab S9 Ultra in landscape, asama in both.
    const TABLET: (f32, f32) = (2960.0, 1848.0);
    const PHONE: (f32, f32) = (1216.0, 2688.0);

    fn height(display: (f32, f32), width: f32, zoom: f32, keyboard: f32) -> Option<f32> {
        surface_height(
            size(px(display.0), px(display.1)),
            width,
            zoom,
            keyboard,
            ROW,
        )
    }

    /// GPUI draws once before Denial's first configure, one screen pixel wide.
    #[test]
    fn nothing_is_asked_before_denial_says_the_width() {
        for display in [TABLET, PHONE, (PHONE.1, PHONE.0)] {
            for zoom in [0.9, 1.0, 1.35, 2.7] {
                assert_eq!(height(display, 1.0 / zoom, zoom, 0.0), None);
                assert_eq!(height(display, 0.0, zoom, 0.0), None);
            }
        }
        assert_eq!(height((0.0, 0.0), 800.0, 1.0, 0.0), None);
    }

    #[test]
    fn the_surface_is_as_high_as_the_screen_above_the_keyboard() {
        // The tablet, at the apps scale 1.5 it is set to.
        let zoom = 0.9 * 1.5;
        let tablet = height(TABLET, TABLET.0 / zoom, zoom, 0.0).unwrap();
        assert!((tablet * zoom - TABLET.1).abs() < 0.5);
        // asama, upright, at scale 2.5, and with its keyboard up.
        let phone = height(PHONE, 486.0 / 0.9, 0.9, 0.0).unwrap();
        assert!((phone * 0.9 - 1074.3).abs() < 0.5);
        let typing = height(PHONE, 486.0 / 0.9, 0.9, 368.0 / 0.9).unwrap();
        assert!((phone - typing - 368.0 / 0.9).abs() < 0.5);
    }

    /// Whatever covers the screen, the height the compositor gets is never 0.
    #[test]
    fn a_keyboard_over_the_whole_screen_leaves_a_row() {
        for keyboard in [1848.0, 5000.0] {
            assert_eq!(height(TABLET, TABLET.0, 1.0, keyboard), Some(ROW));
        }
    }
}
