//! Crop, as geometry: not destructive, a rectangle in image pixels kept
//! inside the image, at least 16 capture lp on a side.

use crate::geom::{Constrain, Handle, Pt, Rect, drag_rect};
use crate::style::Aspect;

/// The smallest crop side, capture lp.
pub const MIN_SIDE_LP: f32 = 16.0;

/// The ratio an aspect keeps for an image of `img` px.
pub fn ratio(aspect: Aspect, img: (f32, f32)) -> Option<f32> {
    match aspect {
        Aspect::Free => None,
        Aspect::Original => Some(img.0 / img.1),
        Aspect::Square => Some(1.0),
    }
}

/// The largest rectangle of `ratio` inside `r`, centred on it.
pub fn fit_aspect(r: &Rect, ratio: f32) -> Rect {
    let (mut w, mut h) = (r.w, r.w / ratio);
    if h > r.h {
        h = r.h;
        w = h * ratio;
    }
    Rect::new(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h)
}

/// A crop that covers the whole image is no crop.
pub fn is_full(r: &Rect, img: (f32, f32)) -> bool {
    r.x <= 0.5 && r.y <= 0.5 && r.w >= img.0 - 1.0 && r.h >= img.1 - 1.0
}

/// `r0` moved by `d`, kept inside the image.
pub fn moved(r0: &Rect, d: Pt, img: (f32, f32)) -> Rect {
    Rect {
        x: (r0.x + d[0]).clamp(0.0, (img.0 - r0.w).max(0.0)),
        y: (r0.y + d[1]).clamp(0.0, (img.1 - r0.h).max(0.0)),
        ..*r0
    }
}

/// `r0` resized by `handle` dragged to `p`, holding `ratio`, kept inside
/// the image and at least `min` px on a side.
pub fn resized(r0: &Rect, handle: Handle, p: Pt, ratio: Option<f32>, min: f32, img: (f32, f32)) -> Rect {
    let p = [p[0].clamp(0.0, img.0), p[1].clamp(0.0, img.1)];
    let mut r = drag_rect(r0, handle, p, Constrain { aspect: ratio, ..Default::default() }).norm();
    r.w = r.w.max(min).min(img.0);
    r.h = r.h.max(min).min(img.1);
    r.x = r.x.min(img.0 - r.w).max(0.0);
    r.y = r.y.min(img.1 - r.h).max(0.0);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMG: (f32, f32) = (1000.0, 2000.0);

    #[test]
    fn an_aspect_takes_the_largest_centred_rectangle() {
        let whole = Rect::new(0.0, 0.0, 1000.0, 2000.0);
        assert_eq!(fit_aspect(&whole, 1.0), Rect::new(0.0, 500.0, 1000.0, 1000.0));
        let wide = Rect::new(100.0, 100.0, 400.0, 100.0);
        assert_eq!(fit_aspect(&wide, 0.5), Rect::new(275.0, 100.0, 50.0, 100.0));
        assert_eq!(ratio(Aspect::Original, IMG), Some(0.5));
        assert_eq!(ratio(Aspect::Free, IMG), None);
    }

    #[test]
    fn a_crop_stays_inside_the_image() {
        let r = Rect::new(100.0, 100.0, 500.0, 500.0);
        assert_eq!(moved(&r, [900.0, -300.0], IMG), Rect::new(500.0, 0.0, 500.0, 500.0));
        let grown = resized(&r, Handle::SE, [5000.0, 5000.0], None, 48.0, IMG);
        assert_eq!(grown, Rect::new(100.0, 100.0, 900.0, 1900.0));
        let tiny = resized(&r, Handle::NW, [599.0, 599.0], None, 48.0, IMG);
        assert_eq!((tiny.w, tiny.h), (48.0, 48.0));
    }

    #[test]
    fn a_whole_image_crop_is_no_crop() {
        assert!(is_full(&Rect::new(0.0, 0.0, 1000.0, 2000.0), IMG));
        assert!(!is_full(&Rect::new(0.0, 0.0, 1000.0, 1990.0), IMG));
    }
}
