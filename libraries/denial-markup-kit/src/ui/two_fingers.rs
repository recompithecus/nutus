//! Two fingers on the canvas. GPUI tells them as a pinch: where their middle
//! is and how much they spread. The view goes where they put it, not held
//! inside the canvas, and settles when one lifts.
//!
//! A second finger ends what the first one drew or moved. What the first had
//! only begun is undone, as two fingers never land at the same moment; a
//! drag that was under way is kept as far as it came, as one step of Undo.

use std::time::{Duration, Instant};

use gpui::{Context, TouchPhase};

use super::editor::Editor;
use super::host::Host;
use super::input::TAP_TRAVEL_TOUCH;
use crate::geom::Pt;

/// A second finger this soon after the first belongs to it.
const TOGETHER: Duration = Duration::from_millis(100);
/// Fingers that only move the picture spread a little too: the zoom chip
/// waits for this much.
const CHIP_FROM: f32 = 0.03;

/// Two fingers that hold the view.
#[derive(Clone, Copy, Debug)]
pub struct Fingers {
    /// Their middle, window u.
    at: Pt,
    /// The scale when they landed.
    s0: f32,
    zoomed: bool,
}

impl<H: Host> Editor<H> {
    /// A step of a pinch about `p`, `delta` the zoom, 0.1 for 10%: of two
    /// fingers on the screen, `touch`, whose middle also carries the
    /// picture, or of a touchpad.
    pub fn pinch(&mut self, p: Pt, delta: f32, phase: TouchPhase, touch: bool, cx: &mut Context<Self>) {
        let held = self.fingers.take();
        if !self.ready() || self.sheet.is_some() {
            return;
        }
        let mut v = self.view_at(Instant::now());
        if touch {
            let started = Fingers { at: p, s0: v.s, zoomed: false };
            let mut fingers = held.filter(|_| phase != TouchPhase::Started).unwrap_or(started);
            v = v.panned(p[0] - fingers.at[0], p[1] - fingers.at[1]);
            fingers.at = p;
            self.fingers = Some(fingers);
        }
        let s = self.clamp_scale(v.s * (1.0 + delta));
        let chip = match &mut self.fingers {
            Some(fingers) => {
                fingers.zoomed |= (s / fingers.s0 - 1.0).abs() > CHIP_FROM;
                fingers.zoomed
            }
            None => true,
        };
        self.set_view(v.zoom_about(s, p), chip);
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.fingers = None;
            self.settle_view();
        }
        cx.notify();
    }

    /// The canvas's touch was taken away.
    pub fn touch_taken(&mut self, cx: &mut Context<Self>) {
        let Some(active) = &self.gesture else {
            return;
        };
        if active.travel < TAP_TRAVEL_TOUCH || active.t0.elapsed() <= TOGETHER {
            self.abort_gesture(cx);
            return;
        }
        let last = active.last;
        self.taken_by(
            move |editor, cx| editor.release(last, cx),
            |editor, cx| {
                editor.abort_gesture(cx);
            },
            cx,
        );
    }

    /// A drag's touch was taken away: `keep`s it as far as it came when a
    /// second finger did that, and `undo`es it when the system did. GPUI
    /// tells the pinch right after the end of the drag, in the same event.
    pub fn taken_by(
        &mut self,
        keep: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        undo: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = this.update(cx, |editor, cx| if editor.fingers.is_some() { keep(editor, cx) } else { undo(editor, cx) });
        });
    }
}

#[cfg(test)]
#[path = "two_fingers_tests.rs"]
mod tests;
