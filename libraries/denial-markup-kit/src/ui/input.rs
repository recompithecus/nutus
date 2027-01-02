//! The canvas's gestures. One finger or the left button draws with the
//! tool from the first sample, with no slop; a tap never draws: it
//! selects, edits a text, places a text box, deselects, or twice on empty
//! canvas toggles the zoom. Touch and pointer differ only in hit floors,
//! hover extras and keys.

use std::time::{Duration, Instant};

use gpui::{Context, Modifiers, MouseButton, ScrollSource, TouchPhase};

use super::host::Host;
use super::editor::{Editor, Source};
use crate::doc::{Mark, Shape, Snapshot};
use crate::geom::{Constrain, Handle, Pt, Rect, dist, snap15};
use crate::marks::{self, MarkHandle};
use crate::style::{self, Tool};
use crate::view::View;

/// A tap: less travel than this, u, in less than `TAP` time.
const TAP_TRAVEL_TOUCH: f32 = 10.0;
const TAP_TRAVEL_POINTER: f32 = 4.0;
const TAP: Duration = Duration::from_millis(400);
/// Two taps this close in time and space zoom (Camera's `DOUBLE_TAP`).
const DOUBLE_TAP: Duration = Duration::from_millis(300);
const DOUBLE_TAP_SLOP: f32 = 30.0;
/// Hold still this long at a stroke's end and it straightens.
const HOLD: Duration = Duration::from_millis(600);
const STRAIGHTEN: u64 = 120;
/// A stroke samples points at least this far apart, u.
const SAMPLE: f32 = 1.5;

/// Hit floors, u: a handle's square and a stroke's reach.
pub fn handle_hit(source: Source) -> f32 {
    if source == Source::Touch { 44.0 } else { 16.0 }
}

pub fn stroke_hit(source: Source) -> f32 {
    if source == Source::Touch { 16.0 } else { 6.0 }
}

/// What crop's drag holds: an edge or corner, or the whole rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropGrab {
    Edge(Handle),
    Move,
}

pub enum Kind {
    Tap,
    Stroke { anchor: Pt },
    Arrow,
    Rect { origin: Pt },
    Move { m0: Mark, before: Snapshot, origin: Pt },
    Resize { m0: Mark, before: Snapshot, handle: MarkHandle },
    Crop { grab: CropGrab, r0: Rect, origin: Pt },
    Caret,
    EndText,
    Pan { v0: View },
}

/// A scroll step, as the view takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    /// A wheel, a touchpad, or the fling after fingers lift: the view stays
    /// inside the canvas.
    Wheel,
    /// Fingers on the screen pan: the view follows them.
    Fingers,
    /// The fingers lifted, or the system took them: the last step, then the
    /// view settles.
    Lifted,
}

impl Scroll {
    /// A scroll from `source` in `phase`, with fingers already panning or
    /// not. GPUI starts every touch pan with `Started` and ends it with
    /// `Ended` or `Cancelled`; a fling's steps follow without a start.
    pub fn of(source: ScrollSource, phase: TouchPhase, fingers: bool) -> Self {
        match (source, phase) {
            (ScrollSource::Touch, TouchPhase::Started) => Scroll::Fingers,
            (ScrollSource::Touch, TouchPhase::Moved) if fingers => Scroll::Fingers,
            (ScrollSource::Touch, TouchPhase::Ended | TouchPhase::Cancelled) if fingers => Scroll::Lifted,
            _ => Scroll::Wheel,
        }
    }
}

/// The one drag in progress.
pub struct Active {
    pub kind: Kind,
    pub source: Source,
    pub t0: Instant,
    pub start: Pt,
    pub last: Pt,
    pub travel: f32,
}

impl<H: Host> Editor<H> {
    /// A press on the canvas at `p` (window u).
    pub fn press(&mut self, p: Pt, button: MouseButton, source: Source, cx: &mut Context<Self>) {
        if !self.ready() || self.sheet.is_some() || self.busy {
            return;
        }
        if self.pop.is_some() {
            self.close_pop();
            cx.notify();
            return;
        }
        // Auto-redact's review: a tap keeps or hides a find; nothing draws.
        if self.find_panel_up() {
            if button == MouseButton::Left {
                self.toggle_find_at(p, source, cx);
            }
            return;
        }
        if button == MouseButton::Left && !self.space && H::press(self, cx) {
            cx.notify();
            return;
        }
        if std::mem::take(&mut self.fingers) {
            // The fingers' end never came: hold the view they left.
            self.view = self.clamp(self.view);
        }
        self.view = self.view_at(Instant::now());
        self.view_tween = None;
        let now = Instant::now();
        let mut active = Active { kind: Kind::Tap, source, t0: now, start: p, last: p, travel: 0.0 };
        if button == MouseButton::Middle || (button == MouseButton::Left && self.space) {
            active.kind = Kind::Pan { v0: self.view };
        } else if button == MouseButton::Left {
            active.kind = self.begin(p, source, cx);
        } else {
            return;
        }
        self.gesture = Some(active);
        cx.notify();
    }

    fn begin(&mut self, p: Pt, source: Source, cx: &mut Context<Self>) -> Kind {
        let pi = self.view.to_img(p);
        if self.text.is_some() {
            return if self.text_box_contains(pi) {
                self.place_caret(pi, cx);
                Kind::Caret
            } else {
                Kind::EndText
            };
        }
        if let Some(crop) = &self.crop {
            return match self.crop_grab_at(p, handle_hit(source)) {
                Some(grab) => Kind::Crop { grab, r0: crop.rect, origin: pi },
                None => Kind::Tap,
            };
        }
        let glyphs = self.glyphs();
        let img_w = self.doc.width as f32;
        if let Some(sel) = self.selected().cloned() {
            if let Some(handle) = self.handle_at(&sel, p, handle_hit(source)) {
                let before = self.doc.snapshot();
                self.lifted = Some(sel.clone());
                self.sync_layer(cx);
                return Kind::Resize { m0: sel, before, handle };
            }
            if marks::hits(&sel, pi, stroke_hit(source) / self.view.s, img_w, glyphs.as_ref()) {
                let before = self.doc.snapshot();
                self.lifted = Some(sel.clone());
                self.sync_layer(cx);
                return Kind::Move { m0: sel, before, origin: pi };
            }
        }
        self.begin_drawing(pi, p, cx)
    }

    fn begin_drawing(&mut self, pi: Pt, p: Pt, cx: &mut Context<Self>) -> Kind {
        let lp = self.px_per_lp();
        let img = (self.doc.width, self.doc.height);
        let width = |table: &[f32; 3], step: usize| style::cap_width(table[step.min(2)], lp, img);
        let id = self.doc.new_id();
        let (kind, mark) = match self.tool {
            Tool::Pen | Tool::Marker => {
                let marker = self.tool == Tool::Marker;
                let (color, step) = if marker { self.styles.marker } else { self.styles.pen };
                let w = width(if marker { &style::MARKER_WIDTHS } else { &style::PEN_WIDTHS }, step);
                let pts = vec![pi];
                let shape = if marker { Shape::Marker { pts, width: w, straight: false } } else { Shape::Pen { pts, width: w, straight: false } };
                self.restart_hold(cx);
                (Kind::Stroke { anchor: p }, Some(Mark { id, color, shape }))
            }
            Tool::Arrow => {
                let (color, step) = self.styles.arrow;
                let shape = Shape::Arrow { a: pi, b: pi, width: width(&style::SHAPE_WIDTHS, step) };
                (Kind::Arrow, Some(Mark { id, color, shape }))
            }
            Tool::Box => {
                let (color, step, filled) = self.styles.boxes;
                let shape = Shape::Box { rect: Rect::new(pi[0], pi[1], 0.0, 0.0), width: width(&style::SHAPE_WIDTHS, step), filled };
                (Kind::Rect { origin: pi }, Some(Mark { id, color, shape }))
            }
            Tool::Redact => {
                let (mode, strength) = self.styles.redact;
                let shape = Shape::Redact { rect: Rect::new(pi[0], pi[1], 0.0, 0.0), mode, strength };
                (Kind::Rect { origin: pi }, Some(Mark { id, color: 0, shape }))
            }
            Tool::Text | Tool::Crop => (Kind::Tap, None),
        };
        self.live = mark;
        kind
    }

    /// The pointer or finger moved to `p` with `pressed` held.
    pub fn drag_to(&mut self, p: Pt, modifiers: Modifiers, cx: &mut Context<Self>) {
        let Some(mut active) = self.gesture.take() else {
            return;
        };
        active.travel += dist(active.last, p);
        active.last = p;
        let pi = self.view.to_img(p);
        let constrain = Constrain { square: modifiers.shift, centre: modifiers.alt, aspect: None };
        match &mut active.kind {
            Kind::Stroke { anchor } => {
                let moved_far = dist(*anchor, p) >= SAMPLE;
                if moved_far {
                    *anchor = p;
                }
                self.extend_stroke(pi, modifiers.shift, moved_far, cx);
            }
            Kind::Arrow => {
                if let Some(Mark { shape: Shape::Arrow { a, b, .. }, .. }) = &mut self.live {
                    *b = if modifiers.shift { snap15(*a, pi) } else { pi };
                }
            }
            Kind::Rect { origin } => {
                let origin = *origin;
                if let Some(Mark { shape: Shape::Box { rect, .. } | Shape::Redact { rect, .. }, .. }) = &mut self.live {
                    *rect = drawn_rect(origin, pi, constrain);
                }
            }
            Kind::Move { m0, origin, .. } => self.lifted = Some(m0.moved([pi[0] - origin[0], pi[1] - origin[1]])),
            Kind::Resize { m0, handle, .. } => {
                // The handle shows off its point: the finger holds the handle.
                let [dx, dy] = marks::handle_offset(m0, *handle);
                let at = [pi[0] - dx / self.view.s, pi[1] - dy / self.view.s];
                self.lifted = Some(marks::reshape(m0, *handle, at, constrain));
            }
            Kind::Crop { grab, r0, origin } => {
                let delta = [pi[0] - origin[0], pi[1] - origin[1]];
                self.drag_crop(*grab, *r0, pi, delta, modifiers.shift);
            }
            Kind::Caret => self.place_caret(pi, cx),
            Kind::Pan { v0 } => {
                let to = v0.panned(p[0] - active.start[0], p[1] - active.start[1]);
                self.set_view(to, false);
            }
            Kind::Tap | Kind::EndText => {}
        }
        self.gesture = Some(active);
        self.refresh_preview();
        cx.notify();
    }

    fn extend_stroke(&mut self, pi: Pt, shift: bool, moved_far: bool, cx: &mut Context<Self>) {
        let s = self.view.s;
        let Some(Mark { shape: Shape::Pen { pts, straight, .. } | Shape::Marker { pts, straight, .. }, .. }) = &mut self.live else {
            return;
        };
        if shift {
            // Shift draws a straight line, snapped to 15°.
            *straight = true;
            let start = pts[0];
            *pts = vec![start, snap15(start, pi)];
            return;
        }
        if *straight {
            if let Some(last) = pts.last_mut() {
                *last = pi;
            }
            return;
        }
        let last = *pts.last().expect("a stroke starts with a point");
        if dist(last, pi) * s >= SAMPLE {
            pts.push(pi);
        }
        if moved_far {
            self.restart_hold(cx);
        }
    }

    /// Restarts the wait for a still finger: after `HOLD`, the stroke
    /// straightens into a line from its start to its end.
    fn restart_hold(&mut self, cx: &mut Context<Self>) {
        let started = self.gesture.as_ref().map(|active| active.t0);
        self.hold = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = this.update(cx, |editor, cx| {
                let same = editor.gesture.as_ref().map(|active| active.t0) == started || started.is_none();
                let Some(Mark { shape: Shape::Pen { pts, straight, .. } | Shape::Marker { pts, straight, .. }, .. }) = &mut editor.live else {
                    return;
                };
                if same && !*straight && pts.len() >= 3 {
                    *straight = true;
                    editor.straighten = Some(editor.look.tween(STRAIGHTEN));
                    cx.notify();
                }
            });
        }));
    }

    /// The press ended at `p`.
    pub fn release(&mut self, p: Pt, cx: &mut Context<Self>) {
        let Some(active) = self.gesture.take() else {
            return;
        };
        self.hold = None;
        let travel = if active.source == Source::Touch { TAP_TRAVEL_TOUCH } else { TAP_TRAVEL_POINTER };
        let straightened = matches!(&self.live, Some(Mark { shape: Shape::Pen { straight: true, .. } | Shape::Marker { straight: true, .. }, .. }));
        let tap = active.travel < travel && active.t0.elapsed() < TAP && !straightened;
        let live = self.live.take();
        let moving = matches!(active.kind, Kind::Move { .. });
        match active.kind {
            Kind::Stroke { .. } | Kind::Arrow | Kind::Rect { .. } => {
                let mut mark = live.expect("a drawing gesture draws a mark");
                if let Shape::Box { rect, .. } | Shape::Redact { rect, .. } = &mut mark.shape {
                    *rect = rect.norm();
                }
                let small = marks::too_small(&mark, 4.0 / self.view.s);
                if tap || small {
                    self.tap(p, active.source, cx);
                } else {
                    let select = !matches!(mark.shape, Shape::Pen { .. } | Shape::Marker { .. });
                    self.add_mark(mark, select, cx);
                }
            }
            Kind::Move { before, .. } | Kind::Resize { before, .. } => {
                let lifted = self.lifted.take();
                if active.travel >= 2.0 {
                    if let Some(mark) = lifted {
                        self.doc.replace(mark);
                        self.doc.commit(before);
                    }
                } else if moving {
                    self.tap(p, active.source, cx);
                }
                self.sync_layer(cx);
            }
            Kind::EndText => self.end_text(cx),
            Kind::Tap if tap => self.tap(p, active.source, cx),
            Kind::Pan { .. } => self.settle_view(),
            Kind::Tap | Kind::Crop { .. } | Kind::Caret => {}
        }
        if self.preview.is_some() {
            self.refresh_preview();
        }
        cx.notify();
    }

    /// Esc during a drag, or the system took the touch: the drag is undone.
    pub fn abort_gesture(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(active) = self.gesture.take() else {
            return false;
        };
        self.hold = None;
        self.live = None;
        if let Some((_, old)) = self.preview.take() {
            self.retired.push(old);
        }
        match active.kind {
            Kind::Move { .. } | Kind::Resize { .. } => {
                self.lifted = None;
                self.sync_layer(cx);
            }
            Kind::Crop { r0, .. } => {
                if let Some(crop) = &mut self.crop {
                    crop.rect = r0;
                }
            }
            _ => {}
        }
        cx.notify();
        true
    }

    fn tap(&mut self, p: Pt, source: Source, cx: &mut Context<Self>) {
        if self.crop.is_some() {
            return;
        }
        let pi = self.view.to_img(p);
        let glyphs = self.glyphs();
        let tol = stroke_hit(source) / self.view.s;
        let hit = marks::hit_test(&self.shown_marks(), pi, tol, self.doc.width as f32, glyphs.as_ref()).map(|mark| (mark.id, matches!(mark.shape, Shape::Text { .. })));
        if let Some((id, is_text)) = hit {
            if is_text && self.sel == Some(id) {
                self.edit_text(id, Some(pi), cx);
            } else {
                self.select(Some(id));
            }
            return;
        }
        if self.tool == Tool::Text && self.doc.out_rect().contains(pi) {
            self.start_text(pi, cx);
            return;
        }
        if self.sel.is_some() {
            self.select(None);
            return;
        }
        let now = Instant::now();
        match self.last_tap.take() {
            Some((at, q)) if now - at < DOUBLE_TAP && dist(p, q) < DOUBLE_TAP_SLOP => self.toggle_zoom(p),
            _ => self.last_tap = Some((now, p)),
        }
    }

    /// The handle of `mark` under `p` (u), within a `hit` u square.
    pub fn handle_at(&self, mark: &Mark, p: Pt, hit: f32) -> Option<MarkHandle> {
        let glyphs = self.glyphs();
        marks::handles(mark, self.doc.width as f32, glyphs.as_ref())
            .into_iter()
            .map(|(handle, at)| {
                let [x, y] = self.view.to_u(at);
                let [dx, dy] = marks::handle_offset(mark, handle);
                (handle, (x + dx - p[0]).abs().max((y + dy - p[1]).abs()))
            })
            .filter(|(_, d)| *d <= hit / 2.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// Wheel: pans; Shift pans sideways; Ctrl zooms at the pointer. Two
    /// fingers on a touchscreen pan through here too, as `scroll` says.
    pub fn wheel(&mut self, p: Pt, delta: Pt, modifiers: Modifiers, scroll: Scroll, cx: &mut Context<Self>) {
        if !self.ready() || self.sheet.is_some() {
            self.fingers = false;
            return;
        }
        self.fingers = scroll != Scroll::Wheel;
        let v = self.view_at(Instant::now());
        let (to, chip) = wheel_step(v, p, delta, modifiers, |s| self.clamp_scale(s));
        self.set_view(to, chip);
        if scroll == Scroll::Lifted {
            self.fingers = false;
            self.settle_view();
        }
        cx.notify();
    }

    /// A pinch, of a touchpad or of two fingers: `delta` is the zoom step,
    /// 0.1 for 10%. Fingers that pinch also pan, and settle when the last
    /// one lifts, at the pan's end.
    pub fn pinch(&mut self, p: Pt, delta: f32, ended: bool, cx: &mut Context<Self>) {
        if !self.ready() || self.sheet.is_some() {
            return;
        }
        let v = self.view_at(Instant::now());
        let s = self.clamp_scale(v.s * (1.0 + delta));
        self.set_view(v.zoom_about(s, p), true);
        if ended && !self.fingers {
            self.settle_view();
        }
        cx.notify();
    }

    /// The pointer hovers at `p`: the mark under it gets an outline.
    pub fn hover_at(&mut self, p: Option<Pt>, cx: &mut Context<Self>) {
        let hover = p.filter(|_| self.ready() && self.crop.is_none() && self.text.is_none()).and_then(|p| {
            let pi = self.view.to_img(p);
            let glyphs = self.glyphs();
            marks::hit_test(&self.shown_marks(), pi, stroke_hit(Source::Pointer) / self.view.s, self.doc.width as f32, glyphs.as_ref()).map(|m| m.id)
        });
        if hover != self.hover {
            self.hover = hover;
            cx.notify();
        }
    }

    /// Nudges the selection by `d` image px, one undo step.
    pub fn nudge(&mut self, d: Pt, cx: &mut Context<Self>) {
        let Some(mark) = self.selected().cloned() else {
            return;
        };
        let before = self.doc.snapshot();
        self.doc.replace(mark.moved(d));
        self.doc.commit(before);
        self.sync_layer(cx);
        cx.notify();
    }

    pub fn straighten_progress(&self, now: Instant) -> f32 {
        self.straighten.map_or(1.0, |tween| denial_look::decelerate(tween.progress(now)))
    }
}

/// The view after a wheel step from `v`, and whether it shows the zoom
/// chip. Ctrl zooms about `p`, to the scale `bound` allows; otherwise the
/// step pans, sideways with Shift. Only a zoom shows the chip: a pan, as
/// each step of a two-finger touch pan arrives, moves the image alone.
fn wheel_step(v: View, p: Pt, delta: Pt, modifiers: Modifiers, bound: impl Fn(f32) -> f32) -> (View, bool) {
    if modifiers.control {
        // GPUI's wheel down is negative: it zooms out.
        (v.zoom_about(bound(v.s * (delta[1] * 0.0022).exp()), p), true)
    } else {
        let (dx, dy) = if modifiers.shift { (delta[1], 0.0) } else { (delta[0], delta[1]) };
        (v.panned(dx, dy), false)
    }
}

/// A box or redaction drawn from `origin` to `p`: Shift square, Alt from
/// the centre.
fn drawn_rect(origin: Pt, p: Pt, constrain: Constrain) -> Rect {
    let (mut w, mut h) = (p[0] - origin[0], p[1] - origin[1]);
    if constrain.square {
        let d = w.abs().max(h.abs());
        w = d.copysign(if w == 0.0 { 1.0 } else { w });
        h = d.copysign(if h == 0.0 { 1.0 } else { h });
    }
    if constrain.centre {
        Rect::new(origin[0] - w, origin[1] - h, 2.0 * w, 2.0 * h)
    } else {
        Rect::new(origin[0], origin[1], w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_rect_holds_shift_and_alt() {
        let plain = drawn_rect([10.0, 10.0], [40.0, 20.0], Constrain::default());
        assert_eq!(plain, Rect::new(10.0, 10.0, 30.0, 10.0));
        let square = drawn_rect([10.0, 10.0], [40.0, 0.0], Constrain { square: true, ..Default::default() });
        assert_eq!(square.norm(), Rect::new(10.0, -20.0, 30.0, 30.0));
        let centred = drawn_rect([10.0, 10.0], [15.0, 12.0], Constrain { centre: true, ..Default::default() });
        assert_eq!(centred.norm(), Rect::new(5.0, 8.0, 10.0, 4.0));
    }

    #[test]
    fn a_wheel_pan_moves_the_image_without_the_zoom_chip() {
        let v = View { s: 0.5, x: 10.0, y: 20.0 };
        let keep = |s: f32| s;
        let (to, chip) = wheel_step(v, [100.0, 100.0], [3.0, -40.0], Modifiers::default(), keep);
        assert_eq!((to, chip), (View { s: 0.5, x: 13.0, y: -20.0 }, false));
        let shift = Modifiers { shift: true, ..Default::default() };
        let (to, chip) = wheel_step(v, [100.0, 100.0], [0.0, -40.0], shift, keep);
        assert_eq!((to, chip), (View { s: 0.5, x: -30.0, y: 20.0 }, false));
    }

    #[test]
    fn a_ctrl_wheel_zooms_about_the_pointer_with_the_zoom_chip() {
        let v = View { s: 0.5, x: 10.0, y: 20.0 };
        let ctrl = Modifiers { control: true, ..Default::default() };
        let (to, chip) = wheel_step(v, [110.0, 70.0], [0.0, 120.0], ctrl, |s: f32| s.min(0.6));
        assert!(chip);
        assert_eq!(to, v.zoom_about(0.6, [110.0, 70.0]));
    }

    #[test]
    fn fingers_pan_from_their_start_to_their_lift_and_a_fling_is_held() {
        use ScrollSource::{Pointer, Touch};
        use TouchPhase::{Cancelled, Ended, Moved, Started};
        assert_eq!(Scroll::of(Touch, Started, false), Scroll::Fingers);
        assert_eq!(Scroll::of(Touch, Moved, true), Scroll::Fingers);
        assert_eq!(Scroll::of(Touch, Ended, true), Scroll::Lifted);
        assert_eq!(Scroll::of(Touch, Cancelled, true), Scroll::Lifted);
        // The fling after the lift, and its end.
        assert_eq!(Scroll::of(Touch, Moved, false), Scroll::Wheel);
        assert_eq!(Scroll::of(Touch, Ended, false), Scroll::Wheel);
        for phase in [Started, Moved, Ended] {
            assert_eq!(Scroll::of(Pointer, phase, true), Scroll::Wheel, "{phase:?}");
        }
    }

    #[test]
    fn hit_floors_follow_the_input() {
        assert_eq!((handle_hit(Source::Touch), handle_hit(Source::Pointer)), (44.0, 16.0));
        assert_eq!((stroke_hit(Source::Touch), stroke_hit(Source::Pointer)), (16.0, 6.0));
    }
}
