//! What a [`modal_sheet`](crate::modal_sheet) needs to come and go as a
//! drawer: its slide from the window's bottom edge ([`SheetSlide`]), the
//! grab handle along its top ([`grab_handle`]) and the grip that lets a
//! finger drag it down ([`grip`]).
//!
//! The slide is Packages' sheet's: up over `motion::SLIDE` on the
//! decelerate curve, away over `motion::IN` on ease-in, its whole height
//! and its shadow. A finger on the grip holds it where it is; let go, it
//! goes back up or away by `motion::sheet_stays`. Reduced motion puts it in
//! place, or away, at once.

use std::time::{Duration, Instant};

use denial_look::{Look, Tween, decelerate, ease_in, lerp, mobile, motion};
use gpui::{
    Context, DispatchPhase, Div, HitboxBehavior, IntoElement, Styled, TouchDragEvent, TouchPhase,
    WeakEntity, Window, canvas, div, prelude::*, px,
};

/// Where a sheet is on its way between under the window's edge and its
/// place, as a share of its travel: 0 in place, 1 away.
#[derive(Clone, Copy, Default)]
pub struct SheetSlide(Slide);

#[derive(Clone, Copy, Default)]
enum Slide {
    /// Under the edge, before it rose.
    #[default]
    Under,
    /// Going up to its place from `from`; at rest once the tween is over.
    Rising { from: f32, tween: Tween },
    /// Under a finger.
    Held(Hold),
    /// Going away from `from`.
    Leaving { from: f32, tween: Tween },
}

#[derive(Clone, Copy)]
struct Hold {
    down: f32,
    /// The finger's last height in the window, when it was there, and how
    /// fast it went down, in logical pixels a second.
    y: f32,
    at: Instant,
    velocity: f32,
}

/// What a sheet did when the finger let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// It goes back up to its place.
    Stays,
    /// It goes away: the sheet is dismissed.
    Leaves,
}

impl SheetSlide {
    /// Starts the slide up, once what the sheet shows first is laid out.
    pub fn rise(&mut self, look: &Look) {
        if let Slide::Under = self.0 {
            self.0 = Slide::Rising {
                from: 1.0,
                tween: look.tween(motion::SLIDE),
            };
        }
    }

    /// Starts the slide away from where it is; it keeps going if it already
    /// left.
    pub fn leave(&mut self, look: &Look) {
        let now = Instant::now();
        if !matches!(self.0, Slide::Leaving { .. }) {
            self.0 = Slide::Leaving {
                from: self.down(now),
                tween: look.tween(motion::IN),
            };
        }
    }

    /// How far down it is, 0 in place to 1 away.
    pub fn down(&self, now: Instant) -> f32 {
        match self.0 {
            Slide::Under => 1.0,
            Slide::Rising { from, tween } => from * (1.0 - decelerate(tween.progress(now))),
            Slide::Held(hold) => hold.down,
            Slide::Leaving { from, tween } => lerp(from, 1.0, ease_in(tween.progress(now))),
        }
    }

    /// How dark what is under it is, 0 to 1: the share of it that shows.
    pub fn shade(&self, now: Instant) -> f32 {
        1.0 - self.down(now)
    }

    /// Whether it moves on its own: a finger moves it otherwise.
    pub fn running(&self, now: Instant) -> bool {
        match self.0 {
            Slide::Rising { tween, .. } | Slide::Leaving { tween, .. } => tween.running(now),
            Slide::Under | Slide::Held(_) => false,
        }
    }

    /// How long until it is away: zero once it is, or while it is not
    /// leaving.
    pub fn leaves_in(&self, now: Instant) -> Duration {
        match self.0 {
            Slide::Leaving { tween, .. } => tween.remaining(now),
            _ => Duration::ZERO,
        }
    }

    /// A finger at height `y` in the window takes the sheet where it is.
    /// False while the sheet is under the edge or leaving.
    pub fn grab(&mut self, y: f32, now: Instant) -> bool {
        if matches!(self.0, Slide::Under | Slide::Leaving { .. }) {
            return false;
        }
        self.0 = Slide::Held(Hold {
            down: self.down(now),
            y,
            at: now,
            velocity: 0.0,
        });
        true
    }

    /// The finger moved to `y`; the sheet's whole travel is `travel`
    /// logical pixels. It never goes above its place.
    pub fn drag(&mut self, y: f32, travel: f32, now: Instant) {
        let Slide::Held(hold) = &mut self.0 else {
            return;
        };
        let moved = y - hold.y;
        let seconds = now.saturating_duration_since(hold.at).as_secs_f32();
        if seconds > 0.0 {
            hold.velocity = lerp(hold.velocity, moved / seconds, motion::FINGER_BLEND);
        }
        hold.down = (hold.down + moved / travel.max(1.0)).clamp(0.0, 1.0);
        hold.y = y;
        hold.at = now;
    }

    /// The finger let go: the sheet goes back up or away. `flung` false,
    /// as when the touch was cancelled, never throws it.
    pub fn release(&mut self, flung: bool, look: &Look, now: Instant) -> Release {
        let Slide::Held(hold) = self.0 else {
            return Release::Stays;
        };
        let still =
            now.saturating_duration_since(hold.at) > Duration::from_millis(motion::SHEET_STILL);
        let velocity = if flung && !still { hold.velocity } else { 0.0 };
        if motion::sheet_stays(1.0 - hold.down, velocity) {
            self.0 = Slide::Rising {
                from: hold.down,
                tween: look.tween(motion::SLIDE),
            };
            Release::Stays
        } else {
            self.0 = Slide::Leaving {
                from: hold.down,
                tween: look.tween(motion::IN),
            };
            Release::Leaves
        }
    }
}

/// A sheet's grab handle: a strip along its top, the whole width, with a
/// pill in its middle. Put a [`grip`] in it.
pub fn grab_handle(look: &Look) -> Div {
    div()
        .flex_none()
        .relative()
        .w_full()
        .h(px(mobile::GRAB_STRIP))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(mobile::GRAB_WIDTH))
                .h(px(mobile::GRAB_THICKNESS))
                .rounded_full()
                .bg(crate::solid(look.palette.secondary)),
        )
}

/// Fills the element it is in (give that `relative()`): a touch that
/// starts there is the sheet's, never a tap or a scroll, and each of its
/// phases goes to `drag`, which says whether it took the touch.
pub fn grip<V: 'static>(
    view: WeakEntity<V>,
    drag: fn(&mut V, &TouchDragEvent, &mut Window, &mut Context<V>) -> bool,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let view = view.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || (event.phase == TouchPhase::Started && !hitbox.is_hovered(window))
                {
                    return;
                }
                let taken = view
                    .update(cx, |view, cx| drag(view, event, window, cx))
                    .unwrap_or(false);
                if taken && event.phase == TouchPhase::Started {
                    window.prevent_default();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(scale: f32) -> Look {
        let mut look = Look::from_settings(&Default::default());
        look.duration_scale = scale;
        look
    }

    #[test]
    fn it_rises_from_under_the_edge_to_its_place() {
        let look = look(1.0);
        let mut slide = SheetSlide::default();
        let now = Instant::now();
        assert_eq!(slide.down(now), 1.0);
        slide.rise(&look);
        assert!(slide.running(now));
        let later = now + Duration::from_millis(motion::SLIDE + 20);
        assert!(slide.down(later) < 1e-3);
        assert!(!slide.running(later));
    }

    #[test]
    fn a_slow_short_drag_goes_back_up_and_a_flick_throws_it_away() {
        let look = look(1.0);
        let start = Instant::now();
        let mut slide = SheetSlide::default();
        slide.rise(&look);
        let rested = start + Duration::from_millis(motion::SLIDE + 20);
        assert!(slide.grab(100.0, rested));
        slide.drag(300.0, 1000.0, rested + Duration::from_millis(500));
        assert!((slide.down(rested) - 0.2).abs() < 1e-3);
        let up = rested + Duration::from_millis(510);
        assert_eq!(slide.release(true, &look, up), Release::Stays);

        let mut flung = SheetSlide::default();
        flung.rise(&look);
        assert!(flung.grab(100.0, rested));
        flung.drag(110.0, 1000.0, rested + Duration::from_millis(8));
        flung.drag(140.0, 1000.0, rested + Duration::from_millis(16));
        let up = rested + Duration::from_millis(20);
        assert_eq!(flung.release(true, &look, up), Release::Leaves);
        assert!(flung.leaves_in(Instant::now()) > Duration::ZERO);
    }

    #[test]
    fn dragged_past_the_keep_line_it_leaves_and_a_cancel_never_throws_it() {
        let look = look(1.0);
        let now = Instant::now() + Duration::from_millis(motion::SLIDE + 20);
        let mut slide = SheetSlide::default();
        slide.rise(&look);
        slide.grab(0.0, now);
        slide.drag(700.0, 1000.0, now + Duration::from_millis(900));
        let later = now + Duration::from_millis(1000);
        assert_eq!(slide.release(true, &look, later), Release::Leaves);

        let mut cancelled = SheetSlide::default();
        cancelled.rise(&look);
        cancelled.grab(0.0, now);
        cancelled.drag(10.0, 1000.0, now + Duration::from_millis(8));
        cancelled.drag(60.0, 1000.0, now + Duration::from_millis(16));
        let up = now + Duration::from_millis(20);
        assert_eq!(cancelled.release(false, &look, up), Release::Stays);
    }

    #[test]
    fn it_never_goes_above_its_place_nor_is_grabbed_while_leaving() {
        let look = look(1.0);
        let now = Instant::now() + Duration::from_millis(motion::SLIDE + 20);
        let mut slide = SheetSlide::default();
        assert!(!slide.grab(0.0, now));
        slide.rise(&look);
        slide.grab(500.0, now);
        slide.drag(0.0, 1000.0, now + Duration::from_millis(100));
        assert_eq!(slide.down(now), 0.0);
        slide.leave(&look);
        assert!(!slide.grab(0.0, now));
    }

    #[test]
    fn reduced_motion_puts_it_in_place_and_away_at_once() {
        let look = look(0.0);
        let mut slide = SheetSlide::default();
        let now = Instant::now();
        slide.rise(&look);
        assert_eq!(slide.down(now), 0.0);
        assert!(!slide.running(now));
        slide.leave(&look);
        assert!(slide.down(Instant::now()) > 0.999);
        assert_eq!(slide.leaves_in(Instant::now()), Duration::ZERO);
    }
}
