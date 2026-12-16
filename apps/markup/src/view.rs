//! The view transform: how the image sits on the canvas. `s` is u per image
//! pixel and (`x`, `y`) where the image's top-left corner lands, in u.
//! Pure, so the editor animates between two of them.

use crate::geom::{Pt, Rect};
use crate::plan::K;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub s: f32,
    pub x: f32,
    pub y: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { s: 1.0, x: 0.0, y: 0.0 }
    }
}

impl View {
    pub fn to_u(&self, p: Pt) -> Pt {
        [self.x + p[0] * self.s, self.y + p[1] * self.s]
    }

    pub fn to_img(&self, p: Pt) -> Pt {
        [(p[0] - self.x) / self.s, (p[1] - self.y) / self.s]
    }

    pub fn rect_to_u(&self, r: &Rect) -> Rect {
        let [x, y] = self.to_u([r.x, r.y]);
        Rect::new(x, y, r.w * self.s, r.h * self.s)
    }

    pub fn lerp(&self, to: &View, t: f32) -> View {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        View { s: mix(self.s, to.s), x: mix(self.x, to.x), y: mix(self.y, to.y) }
    }

    /// Scaled to `s` about the point `at` (u), which stays where it is.
    pub fn zoom_about(&self, s: f32, at: Pt) -> View {
        let [ix, iy] = self.to_img(at);
        View { s, x: at[0] - ix * s, y: at[1] - iy * s }
    }

    pub fn panned(&self, dx: f32, dy: f32) -> View {
        View { x: self.x + dx, y: self.y + dy, ..*self }
    }
}

/// What `fit_image` needs besides the canvas and the image.
#[derive(Clone, Copy, Debug)]
pub struct FitOptions {
    /// The container's width, u.
    pub win_w: f32,
    /// Image pixels per capture lp: the capture's output scale.
    pub capture_scale: f32,
    /// Screen lp per u.
    pub app_unit: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitMode {
    Whole,
    /// A tall capture: the width fits, the top shows.
    Width,
    /// A small image, never shown larger than 4× its capture lp.
    Capped,
}

#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub s: f32,
    pub x: f32,
    pub y: f32,
    pub mode: FitMode,
    /// Drawn with nearest-neighbour sampling: above 2× screen lp per capture lp.
    pub nearest: bool,
}

/// The image's resting place inside the canvas: whole and centred; a tall
/// capture fitted to the width and top-aligned; never larger than 4× its
/// capture lp. Its left and right edges keep `edge_guard` from the window's
/// edges, so a stroke never starts in Denial's Back strip.
pub fn fit_image(canvas: Rect, img: (f32, f32), o: &FitOptions, k: &K) -> Fit {
    let pad_l = k.img_pad.max(k.edge_guard - canvas.x);
    let pad_r = k.img_pad.max(k.edge_guard - (o.win_w - canvas.x - canvas.w));
    let aw = (canvas.w - pad_l - pad_r).max(1.0);
    let ah = (canvas.h - 2.0 * k.img_pad).max(1.0);
    let s_max = 4.0 / (o.capture_scale * o.app_unit);
    let mut s = (aw / img.0).min(ah / img.1);
    let mut mode = FitMode::Whole;
    if img.0 * s < canvas.w / 2.0 && img.1 / img.0 > 3.0 {
        s = aw / img.0;
        mode = FitMode::Width;
    }
    if s > s_max {
        s = s_max;
        if mode != FitMode::Width {
            mode = FitMode::Capped;
        }
    }
    let x = canvas.x + pad_l + (aw - img.0 * s) / 2.0;
    let y = if mode == FitMode::Width {
        canvas.y + k.img_pad
    } else {
        canvas.y + k.img_pad + (ah - img.1 * s) / 2.0
    };
    Fit { s, x, y, mode, nearest: s * o.capture_scale * o.app_unit > 2.0 }
}

/// The view that fits `rect` (image px) into the canvas.
pub fn fit_view(canvas: Rect, rect: &Rect, o: &FitOptions, k: &K) -> View {
    let fit = fit_image(canvas, (rect.w.max(1.0), rect.h.max(1.0)), o, k);
    View { s: fit.s, x: fit.x - rect.x * fit.s, y: fit.y - rect.y * fit.s }
}

/// Zoom as the readout shows it: screen lp per capture lp, in percent.
pub fn zoom_percent(s: f32, capture_scale: f32, app_unit: f32) -> u32 {
    (s * capture_scale * app_unit * 100.0).round().max(0.0) as u32
}

/// The scales a user may zoom between: a little under fitting the whole
/// image, up to 8× its capture lp.
pub fn scale_bounds(fit_s: f32, canvas: Rect, out: &Rect, o: &FitOptions) -> (f32, f32) {
    let whole = fit_s.min((canvas.h - 24.0) / out.h.max(1.0));
    (fit_s.min(whole) * 0.9, 8.0 / (o.capture_scale * o.app_unit))
}

/// An image smaller than the canvas centres on that axis; a larger one keeps
/// its edges at the canvas's edges, 12 u in.
pub fn clamp_view(v: View, canvas: Rect, r: &Rect) -> View {
    let pad = 12.0;
    let (iw, ih) = (r.w * v.s, r.h * v.s);
    let left = v.x + r.x * v.s;
    let top = v.y + r.y * v.s;
    let mut out = v;
    out.x = if iw <= canvas.w - 2.0 * pad {
        canvas.x + (canvas.w - iw) / 2.0 - r.x * v.s
    } else {
        v.x + ((canvas.x + pad).min((canvas.right() - pad - iw).max(left)) - left)
    };
    out.y = if ih <= canvas.h - 2.0 * pad {
        canvas.y + (canvas.h - ih) / 2.0 - r.y * v.s
    } else {
        v.y + ((canvas.y + pad).min((canvas.bottom() - pad - ih).max(top)) - top)
    };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: FitOptions = FitOptions { win_w: 360.0, capture_scale: 3.0, app_unit: 1.125 };

    #[test]
    fn a_point_round_trips_between_u_and_image_px() {
        let v = View { s: 0.25, x: 30.0, y: 70.0 };
        let p = v.to_img(v.to_u([100.0, 400.0]));
        assert!((p[0] - 100.0).abs() < 1e-4 && (p[1] - 400.0).abs() < 1e-4);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_finger() {
        let v = View { s: 0.25, x: 30.0, y: 70.0 };
        let at = [120.0, 300.0];
        let z = v.zoom_about(1.0, at);
        let before = v.to_img(at);
        let after = z.to_img(at);
        assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3);
    }

    #[test]
    fn a_small_image_centres_and_a_large_one_keeps_its_edges() {
        let canvas = Rect::new(6.0, 68.0, 348.0, 542.0);
        let r = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        let small = clamp_view(View { s: 0.1, x: 0.0, y: 0.0 }, canvas, &r);
        assert_eq!(small.x, 6.0 + (348.0 - 100.0) / 2.0);
        let big = clamp_view(View { s: 1.0, x: 500.0, y: -5000.0 }, canvas, &r);
        assert_eq!(big.x, 6.0 + 12.0);
        assert_eq!(big.y, 68.0 + 542.0 - 12.0 - 1000.0);
    }

    #[test]
    fn the_crop_fits_like_the_whole_image() {
        let canvas = Rect::new(6.0, 68.0, 348.0, 542.0);
        let crop = Rect::new(100.0, 200.0, 600.0, 300.0);
        let v = fit_view(canvas, &crop, &O, &K::default());
        let shown = v.rect_to_u(&crop);
        assert!((shown.x - 29.0).abs() < 0.01);
        assert!((shown.centre()[1] - (68.0 + 271.0)).abs() < 0.01);
        assert_eq!(zoom_percent(v.s, 3.0, 1.125), 170);
    }
}
