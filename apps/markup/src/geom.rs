//! Rectangles and points, in whichever space their user says: the app's
//! units for the layout and the view, image pixels for marks.

use serde::{Deserialize, Serialize};

/// A point.
pub type Pt = [f32; 2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_corners(a: Pt, b: Pt) -> Self {
        Self::new(a[0], a[1], b[0] - a[0], b[1] - a[1]).norm()
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn centre(&self) -> Pt {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }

    /// The same rectangle with a positive width and height.
    pub fn norm(&self) -> Self {
        Self {
            x: self.x.min(self.x + self.w),
            y: self.y.min(self.y + self.h),
            w: self.w.abs(),
            h: self.h.abs(),
        }
    }

    pub fn contains(&self, p: Pt) -> bool {
        p[0] >= self.x && p[0] <= self.right() && p[1] >= self.y && p[1] <= self.bottom()
    }

    /// Grown by `by` on every side.
    pub fn outset(&self, by: f32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }

    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }

    pub fn overlaps(&self, other: &Rect) -> bool {
        self.intersect(other).is_some()
    }

    /// The whole pixels this rectangle touches, inside `0..width` ×
    /// `0..height`: x, y, width, height.
    pub fn pixels(&self, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
        let r = self.norm();
        let x0 = r.x.floor().max(0.0) as i64;
        let y0 = r.y.floor().max(0.0) as i64;
        let x1 = (r.right().ceil() as i64).min(width as i64);
        let y1 = (r.bottom().ceil() as i64).min(height as i64);
        (x1 > x0 && y1 > y0).then(|| (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
    }
}

pub fn dist(a: Pt, b: Pt) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Distance from `p` to the segment from `a` to `b`.
pub fn seg_dist(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + t * dx, a[1] + t * dy])
}

/// `b` turned about `a` to the nearest 15° step, at the same distance.
pub fn snap15(a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let d = dx.hypot(dy);
    let step = std::f32::consts::PI / 12.0;
    let angle = (dy.atan2(dx) / step).round() * step;
    [a[0] + angle.cos() * d, a[1] + angle.sin() * d]
}

/// The eight handles of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}

impl Handle {
    pub const ALL: [Handle; 8] = [Handle::NW, Handle::N, Handle::NE, Handle::E, Handle::SE, Handle::S, Handle::SW, Handle::W];

    pub fn west(self) -> bool {
        matches!(self, Handle::NW | Handle::W | Handle::SW)
    }

    pub fn east(self) -> bool {
        matches!(self, Handle::NE | Handle::E | Handle::SE)
    }

    pub fn north(self) -> bool {
        matches!(self, Handle::NW | Handle::N | Handle::NE)
    }

    pub fn south(self) -> bool {
        matches!(self, Handle::SW | Handle::S | Handle::SE)
    }

    pub fn corner(self) -> bool {
        matches!(self, Handle::NW | Handle::NE | Handle::SE | Handle::SW)
    }

    pub fn at(self, r: &Rect) -> Pt {
        let [cx, cy] = r.centre();
        let x = if self.west() { r.x } else if self.east() { r.right() } else { cx };
        let y = if self.north() { r.y } else if self.south() { r.bottom() } else { cy };
        [x, y]
    }
}

/// How a rectangle's resize is held.
#[derive(Clone, Copy, Debug, Default)]
pub struct Constrain {
    /// Keep the width equal to the height.
    pub square: bool,
    /// Grow both sides about the centre.
    pub centre: bool,
    /// Keep this width over height.
    pub aspect: Option<f32>,
}

/// `r0` resized by `handle` dragged to `p`.
pub fn drag_rect(r0: &Rect, handle: Handle, p: Pt, constrain: Constrain) -> Rect {
    let (mut left, mut top, mut right, mut bottom) = (r0.x, r0.y, r0.right(), r0.bottom());
    if handle.west() {
        left = p[0];
    }
    if handle.east() {
        right = p[0];
    }
    if handle.north() {
        top = p[1];
    }
    if handle.south() {
        bottom = p[1];
    }
    if constrain.centre {
        let [cx, cy] = r0.centre();
        if handle.west() || handle.east() {
            let d = (p[0] - cx).abs();
            (left, right) = (cx - d, cx + d);
        }
        if handle.north() || handle.south() {
            let d = (p[1] - cy).abs();
            (top, bottom) = (cy - d, cy + d);
        }
    }
    let aspect = if constrain.square { Some(1.0) } else { constrain.aspect };
    if let Some(a) = aspect {
        let (nw, nh) = ((right - left).abs(), (bottom - top).abs());
        if handle.corner() {
            if nw / a > nh {
                let v = nw / a;
                if handle.north() { top = bottom - v } else { bottom = top + v }
            } else {
                let v = nh * a;
                if handle.west() { left = right - v } else { right = left + v }
            }
        } else if handle.west() || handle.east() {
            let v = nw / a;
            let cy = (top + bottom) / 2.0;
            (top, bottom) = (cy - v / 2.0, cy + v / 2.0);
        } else {
            let v = nh * a;
            let cx = (left + right) / 2.0;
            (left, right) = (cx - v / 2.0, cx + v / 2.0);
        }
    }
    Rect::new(left, top, right - left, bottom - top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_drag_moves_only_its_edges() {
        let r = Rect::new(10.0, 10.0, 100.0, 50.0);
        assert_eq!(drag_rect(&r, Handle::SE, [130.0, 80.0], Constrain::default()), Rect::new(10.0, 10.0, 120.0, 70.0));
        assert_eq!(drag_rect(&r, Handle::N, [999.0, 0.0], Constrain::default()), Rect::new(10.0, 0.0, 100.0, 60.0));
        let flipped = drag_rect(&r, Handle::W, [200.0, 0.0], Constrain::default()).norm();
        assert_eq!(flipped, Rect::new(110.0, 10.0, 90.0, 50.0));
    }

    #[test]
    fn square_centre_and_aspect_hold() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        let square = drag_rect(&r, Handle::SE, [80.0, 30.0], Constrain { square: true, ..Default::default() });
        assert_eq!((square.w, square.h), (80.0, 80.0));
        let centred = drag_rect(&r, Handle::E, [70.0, 0.0], Constrain { centre: true, ..Default::default() });
        assert_eq!((centred.x, centred.w), (30.0, 40.0));
        let wide = drag_rect(&r, Handle::S, [0.0, 100.0], Constrain { aspect: Some(2.0), ..Default::default() });
        assert_eq!((wide.w, wide.h), (200.0, 100.0));
        assert_eq!(wide.centre()[0], 50.0);
    }

    #[test]
    fn snapping_keeps_the_distance_at_15_degrees() {
        let b = snap15([0.0, 0.0], [10.0, 1.0]);
        assert!((b[1]).abs() < 1e-4 && (b[0] - 10.0f32.hypot(1.0)).abs() < 1e-4);
        let diagonal = snap15([0.0, 0.0], [10.0, 9.0]);
        assert!((diagonal[0] - diagonal[1]).abs() < 1e-3);
    }

    #[test]
    fn pixels_round_out_and_clip() {
        let r = Rect::new(-2.5, 3.2, 10.0, 4.0);
        assert_eq!(r.pixels(100, 100), Some((0, 3, 8, 5)));
        assert_eq!(Rect::new(200.0, 0.0, 5.0, 5.0).pixels(100, 100), None);
    }
}
