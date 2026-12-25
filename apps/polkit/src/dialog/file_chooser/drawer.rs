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

use denial_look::{gutter, mobile};
use denial_look_gpui::sheet::{Release, grab_handle, grip};
use denial_look_gpui::{modal_layer, modal_sheet};
use gpui::{
    AnyElement, Context, Div, Stateful, TouchDragEvent, TouchPhase, Window, canvas, prelude::*, px,
    size,
};
use serde_json::Value;

use super::{FileChooser, Phase};

/// The surface's namespace on the phone: the picker's id and the hints
/// Denial's shell reads after it.
pub const LAYER_NAMESPACE: &str = "dev.denial.FileChooser;own-entrance;fills-screen";

impl FileChooser {
    /// The screen's height in the window's units, less the keyboard while
    /// it is up: the surface's height.
    fn screen_height(&self, window: &Window, cx: &gpui::App) -> Option<f32> {
        let display = window.display(cx)?.bounds().size;
        let viewport = window.viewport_size();
        if display.width <= px(0.) || viewport.width <= px(0.) {
            return None;
        }
        // The display's size in the window's own units: the surface spans its width.
        let screen =
            f32::from(display.height) * f32::from(viewport.width) / f32::from(display.width);
        Some(screen - f32::from(window.keyboard_inset().height))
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
        sheet + gutter()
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
