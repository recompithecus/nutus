//! Draws the document at the image's own pixel size: the capture,
//! redactions applied to its real pixels, then the marks with their halos.
//! The saved file and the canvas's tiles are both drawn here, so the screen
//! shows exactly what is saved.

use std::sync::Arc;

use image::RgbaImage;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect as SkRect, Stroke, Transform,
};

use crate::doc::{Mark, RedactMode, Shape};
use crate::font::{Font, Outline};
use crate::geom::{Pt, Rect};
use crate::marks::{arrow_head, reach, stroke_points, text_of};
use crate::redact;
use crate::style::{HALO_ALPHA, MARKER_ALPHA, ink, on_ink};
use crate::text::{Glyphs, baseline};

/// What drawing needs besides the marks.
#[derive(Clone)]
pub struct Canvas {
    /// The capture, straight alpha.
    pub base: Arc<RgbaImage>,
    pub font: Option<Arc<Font>>,
    /// Image pixels per capture lp.
    pub px_per_lp: f32,
}

/// Advances for layout when no font loaded: no text mark can be made then,
/// but a draft's text still has a box.
pub struct NoFont;

impl Glyphs for NoFont {
    fn advance(&self, _: char, size: f32) -> f32 {
        size * 0.55
    }
}

impl Canvas {
    pub fn glyphs(&self) -> &dyn Glyphs {
        match &self.font {
            Some(font) => font.as_ref(),
            None => &NoFont,
        }
    }

    pub fn img_w(&self) -> f32 {
        self.base.width() as f32
    }
}

/// The `region` (whole image px) of the document with `marks`, premultiplied.
pub fn render(canvas: &Canvas, marks: &[Mark], region: (u32, u32, u32, u32)) -> Pixmap {
    let (rx, ry, rw, rh) = region;
    let mut pixmap = Pixmap::new(rw.max(1), rh.max(1)).expect("a region of at least one pixel");
    copy_in(&mut pixmap, &canvas.base, (rx, ry, rw, rh), (0, 0));
    let area = Rect::new(rx as f32, ry as f32, rw as f32, rh as f32);
    for mark in marks.iter().filter(|mark| mark.is_redact()) {
        apply_redaction(&mut pixmap, canvas, mark, &area);
    }
    let to_region = Transform::from_translate(-(rx as f32), -(ry as f32));
    for mark in marks.iter().filter(|mark| !mark.is_redact()) {
        let reach = reach(mark, canvas.img_w(), canvas.glyphs(), canvas.px_per_lp);
        if reach.overlaps(&area) {
            draw_with_halo(&mut pixmap, canvas, mark, to_region, &area);
        }
    }
    pixmap
}

/// A tile of the document: drawn with a margin around it, so a path that
/// crosses its edge is drawn exactly as in the whole image, then cut out.
pub fn render_tile(canvas: &Canvas, marks: &[Mark], region: (u32, u32, u32, u32)) -> Pixmap {
    const MARGIN: u32 = 16;
    let (w, h) = canvas.base.dimensions();
    let (x0, y0) = (region.0.saturating_sub(MARGIN), region.1.saturating_sub(MARGIN));
    let x1 = (region.0 + region.2 + MARGIN).min(w);
    let y1 = (region.1 + region.3 + MARGIN).min(h);
    let wide = render(canvas, marks, (x0, y0, x1 - x0, y1 - y0));
    let size = tiny_skia::IntRect::from_xywh((region.0 - x0) as i32, (region.1 - y0) as i32, region.2.max(1), region.3.max(1));
    size.and_then(|rect| wide.clone_rect(rect)).unwrap_or(wide)
}

/// Straight RGBA, for the saved file.
pub fn to_rgba(pixmap: &Pixmap) -> RgbaImage {
    let mut out = RgbaImage::new(pixmap.width(), pixmap.height());
    for (pixel, source) in out.pixels_mut().zip(pixmap.pixels()) {
        let c = source.demultiply();
        *pixel = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

/// Straight BGRA, as GPUI takes images, `factor` times larger with nearest
/// sampling (a tiny capture shown large keeps its pixels square).
pub fn to_bgra(pixmap: &Pixmap, factor: u32) -> RgbaImage {
    let factor = factor.max(1);
    let (w, h) = (pixmap.width(), pixmap.height());
    let pixels = pixmap.pixels();
    RgbaImage::from_fn(w * factor, h * factor, |x, y| {
        let c = pixels[((y / factor) * w + x / factor) as usize].demultiply();
        image::Rgba([c.blue(), c.green(), c.red(), c.alpha()])
    })
}

/// `image` at half its size, each pixel the average of the 2 × 2 under
/// it: a step of the tiles' mipmaps, so the GPU never shrinks a tile by
/// more than half and small text does not shred.
pub fn half(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    let (hw, hh) = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
    RgbaImage::from_fn(hw, hh, |x, y| {
        let mut sum = [0u32; 4];
        let mut n = 0;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (sx, sy) = (2 * x + dx, 2 * y + dy);
            if sx < w && sy < h {
                for (total, value) in sum.iter_mut().zip(image.get_pixel(sx, sy).0) {
                    *total += value as u32;
                }
                n += 1;
            }
        }
        image::Rgba(sum.map(|total| ((total + n / 2) / n) as u8))
    })
}

/// Copies `src`'s `area` into `pixmap` at `at`, premultiplied.
fn copy_in(pixmap: &mut Pixmap, src: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32), at: (u32, u32)) {
    let width = pixmap.width();
    let data = pixmap.pixels_mut();
    for j in 0..h {
        for i in 0..w {
            let (sx, sy) = (x + i, y + j);
            if sx >= src.width() || sy >= src.height() || at.0 + i >= width {
                continue;
            }
            let [r, g, b, a] = src.get_pixel(sx, sy).0;
            let index = ((at.1 + j) * width + at.0 + i) as usize;
            if let Some(slot) = data.get_mut(index) {
                *slot = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
            }
        }
    }
}

/// Replaces the pixels under a redaction, inside `area`, with the redacted
/// pixels of the capture.
fn apply_redaction(pixmap: &mut Pixmap, canvas: &Canvas, mark: &Mark, area: &Rect) {
    let Shape::Redact { rect, mode, strength } = &mark.shape else {
        return;
    };
    let base = &canvas.base;
    let Some(pixels) = rect.pixels(base.width(), base.height()) else {
        return;
    };
    let pixel_rect = Rect::new(pixels.0 as f32, pixels.1 as f32, pixels.2 as f32, pixels.3 as f32);
    let Some(visible) = pixel_rect.intersect(area) else {
        return;
    };
    let patch = redaction_patch(base, pixels, *mode, *strength, canvas.px_per_lp);
    let from = (visible.x as u32 - pixels.0, visible.y as u32 - pixels.1, visible.w as u32, visible.h as u32);
    copy_in(pixmap, &patch, from, (visible.x as u32 - area.x as u32, visible.y as u32 - area.y as u32));
}

/// The redacted pixels of `pixels` (x, y, w, h) of the capture.
pub fn redaction_patch(base: &RgbaImage, pixels: (u32, u32, u32, u32), mode: RedactMode, strength: usize, px_per_lp: f32) -> RgbaImage {
    match mode {
        RedactMode::Pixelate => {
            let cell = redact::cell_for(strength, px_per_lp, pixels.2.min(pixels.3) as f32);
            redact::pixelate(base, pixels, cell)
        }
        RedactMode::Blur => redact::blur(base, pixels, redact::sigma_for(strength, px_per_lp)),
    }
}

fn has_halo(mark: &Mark) -> bool {
    match &mark.shape {
        Shape::Pen { .. } | Shape::Arrow { .. } | Shape::Box { .. } => true,
        Shape::Text { label, .. } => !label,
        _ => false,
    }
}

/// Draws a mark, first its halo: offset 1 lp down, blurred 3 lp, black or
/// white under black ink, at `HALO_ALPHA`.
fn draw_with_halo(pixmap: &mut Pixmap, canvas: &Canvas, mark: &Mark, to_region: Transform, area: &Rect) {
    if has_halo(mark) {
        let lp = canvas.px_per_lp;
        let sigma = 1.5 * lp;
        let margin = (3.0 * sigma).ceil() + lp + 1.0;
        let ink_bounds = crate::marks::bounds(mark, canvas.img_w(), canvas.glyphs()).outset(margin);
        if let Some(cut) = ink_bounds.intersect(&area.outset(margin)) {
            // On whole pixels, so every tile draws the same halo.
            let (x0, y0) = (cut.x.floor(), cut.y.floor());
            let shadow_area = Rect::new(x0, y0, cut.right().ceil() - x0, cut.bottom().ceil() - y0);
            let (sw, sh) = (shadow_area.w as u32 + 1, shadow_area.h as u32 + 1);
            if let Some(mut shadow) = Pixmap::new(sw, sh) {
                let halo = if ink(mark.color) == 0x000000 { 0xFFFFFF } else { 0x000000 };
                let shift = Transform::from_translate(-shadow_area.x, -shadow_area.y + lp);
                draw_mark(&mut shadow, canvas, mark, shift, Some(color(halo, 1.0)));
                redact::gaussian(shadow.data_mut(), sw as usize, sh as usize, sigma);
                let paint = PixmapPaint { opacity: HALO_ALPHA, ..PixmapPaint::default() };
                let at = to_region.pre_translate(shadow_area.x, shadow_area.y);
                pixmap.draw_pixmap(0, 0, shadow.as_ref(), &paint, at, None);
            }
        }
    }
    draw_mark(pixmap, canvas, mark, to_region, None);
}

pub fn color(rgb: u32, alpha: f32) -> Color {
    let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
    Color::from_rgba(channel(16), channel(8), channel(0), alpha.clamp(0.0, 1.0)).unwrap_or(Color::BLACK)
}

fn paint_of(c: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(c);
    paint.anti_alias = true;
    paint
}

/// Draws `mark` with `transform`, in its ink or in `only` (a halo's colour).
pub fn draw_mark(pixmap: &mut Pixmap, canvas: &Canvas, mark: &Mark, transform: Transform, only: Option<Color>) {
    let ink_color = only.unwrap_or_else(|| color(ink(mark.color), 1.0));
    match &mark.shape {
        Shape::Pen { pts, width, straight } => {
            if let Some(path) = stroke_path(&stroke_points(pts, *straight)) {
                pixmap.stroke_path(&path, &paint_of(ink_color), &stroke(*width, LineCap::Round), transform, None);
            }
        }
        Shape::Marker { pts, width, straight } => {
            let mut c = ink_color;
            c.apply_opacity(MARKER_ALPHA);
            if let Some(path) = stroke_path(&stroke_points(pts, *straight)) {
                pixmap.stroke_path(&path, &paint_of(c), &stroke(*width, LineCap::Butt), transform, None);
            }
        }
        Shape::Arrow { a, b, width } => {
            let (shaft, head) = arrow_paths(*a, *b, *width);
            let paint = paint_of(ink_color);
            if let Some(shaft) = shaft {
                pixmap.stroke_path(&shaft, &paint, &stroke(*width, LineCap::Round), transform, None);
            }
            if let Some(head) = head {
                pixmap.fill_path(&head, &paint, FillRule::Winding, transform, None);
                pixmap.stroke_path(&head, &paint, &stroke((width * 0.5).max(1.0), LineCap::Round), transform, None);
            }
        }
        Shape::Box { rect, width, filled } => {
            let r = rect.norm();
            let Some(sk) = SkRect::from_xywh(r.x, r.y, r.w.max(0.01), r.h.max(0.01)) else {
                return;
            };
            let path = PathBuilder::from_rect(sk);
            if *filled {
                pixmap.fill_path(&path, &paint_of(ink_color), FillRule::Winding, transform, None);
            } else {
                pixmap.stroke_path(&path, &paint_of(ink_color), &stroke(*width, LineCap::Butt), transform, None);
            }
        }
        Shape::Text { .. } => draw_text(pixmap, canvas, mark, transform, only),
        Shape::Redact { .. } => {}
    }
}

fn stroke(width: f32, cap: LineCap) -> Stroke {
    Stroke { width, line_cap: cap, line_join: LineJoin::Round, ..Stroke::default() }
}

/// A stroke through `pts` as Catmull-Rom curves; one point is a dot.
pub fn stroke_path(pts: &[Pt]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for segment in stroke_segments(pts) {
        match segment {
            Segment::Move(p) => path.move_to(p[0], p[1]),
            Segment::Line(p) => path.line_to(p[0], p[1]),
            Segment::Cubic(c1, c2, p) => path.cubic_to(c1[0], c1[1], c2[0], c2[1], p[0], p[1]),
        }
    }
    path.finish()
}

/// One step of a stroke's outline, shared by both renderers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move(Pt),
    Line(Pt),
    Cubic(Pt, Pt, Pt),
}

/// The curve through `pts`: Catmull-Rom as cubic Béziers.
pub fn stroke_segments(pts: &[Pt]) -> Vec<Segment> {
    match pts {
        [] => Vec::new(),
        [a] => vec![Segment::Move(*a), Segment::Line([a[0] + 0.01, a[1]])],
        [a, b] => vec![Segment::Move(*a), Segment::Line(*b)],
        _ => {
            let n = pts.len();
            let mut segments = vec![Segment::Move(pts[0])];
            for i in 0..n - 1 {
                let p0 = pts[i.saturating_sub(1)];
                let (p1, p2) = (pts[i], pts[i + 1]);
                let p3 = pts[(i + 2).min(n - 1)];
                let c1 = [p1[0] + (p2[0] - p0[0]) / 6.0, p1[1] + (p2[1] - p0[1]) / 6.0];
                let c2 = [p2[0] - (p3[0] - p1[0]) / 6.0, p2[1] - (p3[1] - p1[1]) / 6.0];
                segments.push(Segment::Cubic(c1, c2, p2));
            }
            segments
        }
    }
}

/// An arrow's shaft and head, as points: the shaft's ends, then the head's
/// tip and its two back corners.
pub fn arrow_points(a: Pt, b: Pt, width: f32) -> ([Pt; 2], [Pt; 3]) {
    let d = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-3);
    let (ux, uy) = ((b[0] - a[0]) / d, (b[1] - a[1]) / d);
    let (length, half) = arrow_head(width);
    let head_length = length.min(d * 0.6);
    let head_half = half * (head_length / length);
    let base = [b[0] - ux * head_length, b[1] - uy * head_length];
    let shaft_end = [base[0] + ux * head_length * 0.3, base[1] + uy * head_length * 0.3];
    let left = [base[0] - uy * head_half, base[1] + ux * head_half];
    let right = [base[0] + uy * head_half, base[1] - ux * head_half];
    ([a, shaft_end], [b, left, right])
}

fn arrow_paths(a: Pt, b: Pt, width: f32) -> (Option<Path>, Option<Path>) {
    let ([s0, s1], [tip, left, right]) = arrow_points(a, b, width);
    let mut shaft = PathBuilder::new();
    shaft.move_to(s0[0], s0[1]);
    shaft.line_to(s1[0], s1[1]);
    let mut head = PathBuilder::new();
    head.move_to(tip[0], tip[1]);
    head.line_to(left[0], left[1]);
    head.line_to(right[0], right[1]);
    head.close();
    (shaft.finish(), head.finish())
}

struct SkOutline<'a>(&'a mut PathBuilder);

impl Outline for SkOutline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// A text mark: a label's rounded fill, then the glyphs.
fn draw_text(pixmap: &mut Pixmap, canvas: &Canvas, mark: &Mark, transform: Transform, only: Option<Color>) {
    let Shape::Text { text, size, label, .. } = &mark.shape else {
        return;
    };
    let Some(b) = text_of(mark, canvas.img_w(), canvas.glyphs()) else {
        return;
    };
    let rgb = ink(mark.color);
    if *label
        && let Some(rect) = SkRect::from_xywh(b.x, b.y, b.w, b.h)
        && let Some(path) = rounded_rect(rect, size * 0.3)
    {
        pixmap.fill_path(&path, &paint_of(only.unwrap_or_else(|| color(rgb, 1.0))), FillRule::Winding, transform, None);
    }
    let Some(font) = &canvas.font else {
        return;
    };
    let text_color = only.unwrap_or_else(|| color(if *label { on_ink(rgb) } else { rgb }, 1.0));
    let mut path = PathBuilder::new();
    for (index, line) in b.lines.iter().enumerate() {
        let mut x = b.x + b.pad_x;
        let y = b.y + b.pad_y + index as f32 * b.line_height + baseline(*size);
        for c in text[line.start..line.end].chars() {
            x += font.outline(c, *size, [x, y], &mut SkOutline(&mut path));
        }
    }
    if let Some(path) = path.finish() {
        pixmap.fill_path(&path, &paint_of(text_color), FillRule::Winding, transform, None);
    }
}

pub fn rounded_rect(r: SkRect, radius: f32) -> Option<Path> {
    let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
    // A quarter circle as one cubic: the handle length over the radius.
    let k = radius * 0.5523;
    let mut path = PathBuilder::new();
    path.move_to(x0 + radius, y0);
    path.line_to(x1 - radius, y0);
    path.cubic_to(x1 - radius + k, y0, x1, y0 + radius - k, x1, y0 + radius);
    path.line_to(x1, y1 - radius);
    path.cubic_to(x1, y1 - radius + k, x1 - radius + k, y1, x1 - radius, y1);
    path.line_to(x0 + radius, y1);
    path.cubic_to(x0 + radius - k, y1, x0, y1 - radius + k, x0, y1 - radius);
    path.line_to(x0, y0 + radius);
    path.cubic_to(x0, y0 + radius - k, x0 + radius - k, y0, x0 + radius, y0);
    path.close();
    path.finish()
}

#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
