//! The picture of a clip at one time: the recording's frame, the
//! redactions in its pixels, and every mark that shows then. The editor's
//! playback and the saved file both come from `compose`, so the file holds
//! what the editor showed. The marks are drawn by the same code that draws
//! Markup's (`denial_markup_kit::raster`).

use std::collections::BTreeMap;
use std::sync::Arc;

use denial_markup_kit::doc::{Mark, Shape};
use denial_markup_kit::font::Font;
use denial_markup_kit::geom::{Pt, Rect};
use denial_markup_kit::raster::{self, Canvas};
use image::RgbaImage;

use crate::model::{Span, alpha_at, shows_at};

/// What is drawn over the frames: the marks in the recording's own pixels,
/// and when each shows.
#[derive(Clone)]
pub struct Scene {
    pub marks: Vec<Mark>,
    pub spans: BTreeMap<u64, Span>,
    /// The recording's pixels per lp: mark sizes are in lp.
    pub px_per_lp: f32,
    pub font: Option<Arc<Font>>,
}

/// `mark` for a picture `s` times the recording's size.
pub fn scaled(mark: &Mark, s: f32) -> Mark {
    let p = |p: &Pt| [p[0] * s, p[1] * s];
    let r = |r: &Rect| Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
    let shape = match &mark.shape {
        Shape::Pen { pts, width, straight } => Shape::Pen { pts: pts.iter().map(p).collect(), width: width * s, straight: *straight },
        Shape::Marker { pts, width, straight } => Shape::Marker { pts: pts.iter().map(p).collect(), width: width * s, straight: *straight },
        Shape::Arrow { a, b, width } => Shape::Arrow { a: p(a), b: p(b), width: width * s },
        Shape::Box { rect, width, filled } => Shape::Box { rect: r(rect), width: width * s, filled: *filled },
        Shape::Text { x, y, text, size, label, fixed_w } => {
            Shape::Text { x: x * s, y: y * s, text: text.clone(), size: size * s, label: *label, fixed_w: fixed_w.map(|w| w * s) }
        }
        Shape::Redact { rect, mode, strength } => Shape::Redact { rect: r(rect), mode: *mode, strength: *strength },
    };
    Mark { id: mark.id, color: mark.color, shape }
}

/// A drawn picture as straight RGBA. A recording's frame is opaque and a
/// mark drawn over it keeps it so, so the drawn bytes are the pixels.
fn pixels(pixmap: tiny_skia::Pixmap) -> RgbaImage {
    let (w, h) = (pixmap.width(), pixmap.height());
    RgbaImage::from_raw(w, h, pixmap.take()).expect("a pixmap's own size")
}

/// The pixels `marks` can change in `canvas`'s picture: x, y, width, height.
fn reach_of(canvas: &Canvas, marks: &[Mark]) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = canvas.base.dimensions();
    let mut all: Option<Rect> = None;
    for mark in marks {
        let r = denial_markup_kit::marks::reach(mark, canvas.img_w(), canvas.glyphs(), canvas.px_per_lp);
        all = Some(match all {
            None => r,
            Some(a) => {
                let (x, y) = (a.x.min(r.x), a.y.min(r.y));
                Rect::new(x, y, a.right().max(r.right()) - x, a.bottom().max(r.bottom()) - y)
            }
        });
    }
    all?.pixels(w, h)
}

/// Draws `marks` over `frame`, mixed in by `alpha`. Only the pixels the
/// marks reach are drawn and written, so a frame costs what its marks
/// cover, not its size.
fn draw_over(frame: Arc<RgbaImage>, marks: &[Mark], font: Option<Arc<Font>>, px_per_lp: f32, alpha: f32) -> Arc<RgbaImage> {
    let canvas = Canvas { base: frame, font, px_per_lp };
    let Some(part) = reach_of(&canvas, marks) else {
        return canvas.base;
    };
    let patch = pixels(raster::render(&canvas, marks, part));
    let mut picture = Arc::unwrap_or_clone(canvas.base);
    let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
    let (x0, y0, pw, ph) = part;
    let stride = picture.width() as usize * 4;
    let (under, over) = (picture.as_mut(), patch.as_raw());
    for row in 0..ph as usize {
        let from = &over[row * pw as usize * 4..(row + 1) * pw as usize * 4];
        let at = (y0 as usize + row) * stride + x0 as usize * 4;
        let to = &mut under[at..at + from.len()];
        if a >= 256 {
            to.copy_from_slice(from);
        } else {
            for (u, o) in to.iter_mut().zip(from) {
                *u = ((*u as u32 * (256 - a) + *o as u32 * a) >> 8) as u8;
            }
        }
    }
    Arc::new(picture)
}

/// The clip's picture at `t`.
///
/// `frame` is the recording's frame then, `scale` times its own size.
/// `region` is the part wanted, in the frame's pixels: the crop, or the
/// whole. With `ramps` a timed mark fades in and out over 0.1 s, as in the
/// playing and the saved clip; without, it shows whole, as while paused.
pub fn compose(frame: Arc<RgbaImage>, scene: &Scene, t: f64, scale: f32, region: (u32, u32, u32, u32), ramps: bool) -> RgbaImage {
    let (w, h) = frame.dimensions();
    let mut solid = Vec::new();
    let mut fading = Vec::new();
    for mark in &scene.marks {
        let span = scene.spans.get(&mark.id).copied();
        if !shows_at(span, t) {
            continue;
        }
        let alpha = alpha_at(mark, span, t);
        let drawn = if scale == 1.0 { mark.clone() } else { scaled(mark, scale) };
        if !ramps || alpha >= 1.0 {
            solid.push(drawn);
        } else if alpha > 0.0 {
            fading.push((drawn, alpha));
        }
    }
    let px_per_lp = scene.px_per_lp * scale;
    let mut picture = frame;
    if !solid.is_empty() {
        picture = draw_over(picture, &solid, scene.font.clone(), px_per_lp, 1.0);
    }
    // A fading mark is drawn over what is there and mixed in by its share.
    for (mark, alpha) in fading {
        picture = draw_over(picture, std::slice::from_ref(&mark), scene.font.clone(), px_per_lp, alpha);
    }
    let picture = Arc::unwrap_or_clone(picture);
    if region == (0, 0, w, h) { picture } else { image::imageops::crop_imm(&picture, region.0, region.1, region.2, region.3).to_image() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use denial_markup_kit::doc::RedactMode;

    fn frame(w: u32, h: u32) -> Arc<RgbaImage> {
        // A checker of two greys, so a redaction changes it.
        Arc::new(RgbaImage::from_fn(w, h, |x, y| if (x / 2 + y / 2) % 2 == 0 { image::Rgba([40, 40, 40, 255]) } else { image::Rgba([200, 200, 200, 255]) }))
    }

    fn scene(marks: Vec<Mark>, spans: &[(u64, Span)]) -> Scene {
        Scene { marks, spans: spans.iter().copied().collect(), px_per_lp: 1.0, font: None }
    }

    fn arrow() -> Mark {
        Mark { id: 1, color: 0, shape: Shape::Arrow { a: [10.0, 30.0], b: [50.0, 30.0], width: 6.0 } }
    }

    fn redact() -> Mark {
        Mark { id: 2, color: 0, shape: Shape::Redact { rect: Rect::new(8.0, 8.0, 16.0, 8.0), mode: RedactMode::Pixelate, strength: 2 } }
    }

    fn red(image: &RgbaImage, x: u32, y: u32) -> bool {
        let [r, g, b, _] = image.get_pixel(x, y).0;
        r > 180 && g < 110 && b < 110
    }

    #[test]
    fn a_frame_with_nothing_showing_is_the_frame() {
        let base = frame(64, 64);
        let out = compose(base.clone(), &scene(vec![arrow()], &[(1, [3.0, 6.0])]), 1.0, 1.0, (0, 0, 64, 64), true);
        assert_eq!(out, *base);
    }

    #[test]
    fn a_timed_mark_is_drawn_inside_its_span_only_and_ramps_at_its_ends() {
        let base = frame(64, 64);
        let s = scene(vec![arrow()], &[(1, [3.0, 6.0])]);
        let at = |t: f64, ramps: bool| compose(base.clone(), &s, t, 1.0, (0, 0, 64, 64), ramps);
        assert!(red(&at(4.0, true), 25, 30), "whole in the middle");
        assert!(!red(&at(2.9, true), 25, 30) && !red(&at(6.0, true), 25, 30), "gone outside");
        let half = at(3.05, true);
        let [r, _, _, _] = half.get_pixel(25, 30).0;
        let [full, _, _, _] = at(4.0, true).get_pixel(25, 30).0;
        let [none, _, _, _] = base.get_pixel(25, 30).0;
        assert!((r as i32 - (full as i32 + none as i32) / 2).abs() <= 3, "half way in: {r} between {none} and {full}");
        assert!(red(&at(3.05, false), 25, 30), "paused, a live mark shows whole");
    }

    #[test]
    fn a_redaction_replaces_the_frame_s_pixels_and_cuts_hard() {
        let base = frame(64, 64);
        let s = scene(vec![redact()], &[(2, [3.0, 6.0])]);
        let at = |t: f64| compose(base.clone(), &s, t, 1.0, (0, 0, 64, 64), true);
        let inside = |image: &RgbaImage| (9..23).flat_map(|x| (9..15).map(move |y| (x, y))).all(|(x, y)| {
            let v = image.get_pixel(x, y).0[0];
            v > 60 && v < 180
        });
        assert!(inside(&at(3.0)), "covered from its first frame");
        assert!(inside(&at(5.99)), "covered to its last");
        assert_eq!(at(6.0), *base);
        assert_eq!(at(2.99), *base);
        assert_eq!(at(4.0).get_pixel(40, 40), base.get_pixel(40, 40));
    }

    #[test]
    fn a_smaller_picture_holds_the_same_marks_at_its_own_size() {
        let s = scene(vec![arrow()], &[]);
        let small = compose(frame(32, 32), &s, 0.0, 0.5, (0, 0, 32, 32), true);
        assert!(red(&small, 12, 15), "the arrow at half size");
        assert!(!red(&small, 12, 25));
        let m = scaled(&redact(), 0.5);
        assert_eq!(m.shape, Shape::Redact { rect: Rect::new(4.0, 4.0, 8.0, 4.0), mode: RedactMode::Pixelate, strength: 2 });
    }

    #[test]
    fn the_crop_is_cut_out_of_the_composed_picture() {
        let s = scene(vec![arrow()], &[]);
        let out = compose(frame(64, 64), &s, 0.0, 1.0, (8, 20, 40, 20), true);
        assert_eq!(out.dimensions(), (40, 20));
        assert!(red(&out, 17, 10), "the arrow, moved by the crop's corner");
        let fading = scene(vec![arrow()], &[(1, [0.0, 1.0])]);
        let out = compose(frame(64, 64), &fading, 0.05, 1.0, (8, 20, 40, 20), true);
        assert_eq!(out.dimensions(), (40, 20));
    }
}
