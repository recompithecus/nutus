//! Marks drawn by GPUI over the tiles while they move: the stroke under the
//! finger, a mark being moved or typed, marks the tiles do not show yet.
//! Same geometry as `raster`, at the view's scale; no halo, which the tiles
//! add once the mark rests.

use std::sync::Arc;

use gpui::{
    Bounds, Corners, FillOptions, FillRule, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, RenderImage, StrokeOptions,
    Window, fill, point, px, quad, size,
};

use crate::doc::{Mark, Shape};
use crate::font::{Font, Outline};
use crate::geom::{Pt, Rect};
use crate::marks::text_of;
use crate::raster::{Segment, arrow_points, stroke_segments};
use crate::style::{MARKER_ALPHA, ink, on_ink};
use crate::text::{Glyphs, baseline};
use crate::view::View;

pub fn hsla(rgb: u32, alpha: f32) -> Hsla {
    denial_look_gpui::color(rgb, alpha)
}

pub fn pt(p: Pt) -> gpui::Point<Pixels> {
    point(px(p[0]), px(p[1]))
}

pub fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds::new(point(px(r.x), px(r.y)), size(px(r.w.max(0.0)), px(r.h.max(0.0))))
}

fn stroke(width: f32, cap: LineCap) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: cap,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
}

fn nonzero_fill() -> PathBuilder {
    PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule: FillRule::NonZero }))
}

fn trace(builder: &mut PathBuilder, segments: &[Segment], v: &View) {
    for segment in segments {
        match *segment {
            Segment::Move(p) => builder.move_to(pt(v.to_u(p))),
            Segment::Line(p) => builder.line_to(pt(v.to_u(p))),
            Segment::Cubic(c1, c2, p) => builder.cubic_bezier_to(pt(v.to_u(p)), pt(v.to_u(c1)), pt(v.to_u(c2))),
        }
    }
}

/// The points of a stroke `morph` of the way to its chord.
fn morphed(pts: &[Pt], morph: f32) -> Vec<Pt> {
    let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else {
        return Vec::new();
    };
    if morph >= 1.0 {
        return vec![a, b];
    }
    let n = pts.len().max(2) - 1;
    pts.iter()
        .enumerate()
        .map(|(i, p)| {
            let t = i as f32 / n as f32;
            let on_line = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            [p[0] + (on_line[0] - p[0]) * morph, p[1] + (on_line[1] - p[1]) * morph]
        })
        .collect()
}

/// What drawing a mark live needs besides the mark.
#[derive(Clone)]
pub struct Scene<'a> {
    pub view: View,
    pub font: Option<&'a Arc<Font>>,
    pub glyphs: &'a dyn Glyphs,
    pub img_w: f32,
    /// How far a straightening stroke is along to its chord.
    pub morph: f32,
    /// A redaction's preview: its rect and its pixels.
    pub preview: Option<(Rect, Arc<RenderImage>)>,
    /// Everything drawn at this opacity: a deleted mark fades.
    pub alpha: f32,
}

pub fn paint_mark(window: &mut Window, mark: &Mark, scene: &Scene) {
    let v = &scene.view;
    let rgb = ink(mark.color);
    let hsla = |rgb: u32, alpha: f32| hsla(rgb, alpha * scene.alpha);
    match &mark.shape {
        Shape::Pen { pts, width, straight } | Shape::Marker { pts, width, straight } => {
            let marker = matches!(mark.shape, Shape::Marker { .. });
            let pts = if *straight { morphed(pts, scene.morph) } else { pts.clone() };
            let mut builder = stroke(width * v.s, if marker { LineCap::Butt } else { LineCap::Round });
            trace(&mut builder, &stroke_segments(&pts), v);
            if let Ok(path) = builder.build() {
                window.paint_path(path, hsla(rgb, if marker { MARKER_ALPHA } else { 1.0 }));
            }
        }
        Shape::Arrow { a, b, width } => {
            let ([s0, s1], [tip, left, right]) = arrow_points(*a, *b, *width);
            let mut shaft = stroke(width * v.s, LineCap::Round);
            shaft.move_to(pt(v.to_u(s0)));
            shaft.line_to(pt(v.to_u(s1)));
            if let Ok(path) = shaft.build() {
                window.paint_path(path, hsla(rgb, 1.0));
            }
            for mut head in [nonzero_fill(), stroke((width * 0.5).max(1.0) * v.s, LineCap::Round)] {
                head.move_to(pt(v.to_u(tip)));
                head.line_to(pt(v.to_u(left)));
                head.line_to(pt(v.to_u(right)));
                head.close();
                if let Ok(path) = head.build() {
                    window.paint_path(path, hsla(rgb, 1.0));
                }
            }
        }
        Shape::Box { rect, width, filled } => {
            let r = v.rect_to_u(&rect.norm());
            if *filled {
                window.paint_quad(fill(bounds(r), hsla(rgb, 1.0)));
            } else {
                let mut builder = stroke(width * v.s, LineCap::Butt);
                builder.add_polygon(&[pt([r.x, r.y]), pt([r.right(), r.y]), pt([r.right(), r.bottom()]), pt([r.x, r.bottom()])], true);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, hsla(rgb, 1.0));
                }
            }
        }
        Shape::Text { .. } => paint_text(window, mark, scene),
        Shape::Redact { rect, .. } => {
            let r = rect.norm();
            match &scene.preview {
                Some((at, image)) if *at == r => {
                    let shown = bounds(v.rect_to_u(&r));
                    let _ = window.paint_image(shown, shown, Corners::default(), image.clone(), 0, false);
                }
                _ => window.paint_quad(fill(bounds(v.rect_to_u(&r)), hsla(0x000000, 0.35))),
            }
        }
    }
}

struct GpuiOutline<'a> {
    builder: &'a mut PathBuilder,
    view: View,
}

impl Outline for GpuiOutline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.builder.move_to(pt(self.view.to_u([x, y])));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.builder.line_to(pt(self.view.to_u([x, y])));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.builder.curve_to(pt(self.view.to_u([x, y])), pt(self.view.to_u([x1, y1])));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.builder.cubic_bezier_to(pt(self.view.to_u([x, y])), pt(self.view.to_u([x1, y1])), pt(self.view.to_u([x2, y2])));
    }
    fn close(&mut self) {
        self.builder.close();
    }
}

fn paint_text(window: &mut Window, mark: &Mark, scene: &Scene) {
    let Shape::Text { text, size, label, .. } = &mark.shape else {
        return;
    };
    let Some(b) = text_of(mark, scene.img_w, scene.glyphs) else {
        return;
    };
    let v = &scene.view;
    let rgb = ink(mark.color);
    let hsla = |rgb: u32, alpha: f32| hsla(rgb, alpha * scene.alpha);
    if *label {
        let r = v.rect_to_u(&Rect::new(b.x, b.y, b.w, b.h));
        let radius = px((size * 0.3 * v.s).min(r.h / 2.0));
        window.paint_quad(quad(bounds(r), Corners::all(radius), hsla(rgb, 1.0), 0.0, hsla(0, 0.0), Default::default()));
    }
    let Some(font) = scene.font else {
        return;
    };
    let mut builder = nonzero_fill();
    let mut any = false;
    for (index, line) in b.lines.iter().enumerate() {
        let mut x = b.x + b.pad_x;
        let y = b.y + b.pad_y + index as f32 * b.line_height + baseline(*size);
        for c in text[line.start..line.end].chars() {
            any |= !c.is_whitespace();
            x += font.outline(c, *size, [x, y], &mut GpuiOutline { builder: &mut builder, view: *v });
        }
    }
    if any && let Ok(path) = builder.build() {
        window.paint_path(path, hsla(if *label { on_ink(rgb) } else { rgb }, 1.0));
    }
}

/// The caret's colour on a text mark.
pub fn caret_ink(mark: &Mark) -> u32 {
    match &mark.shape {
        Shape::Text { label: true, .. } => on_ink(ink(mark.color)),
        _ => ink(mark.color),
    }
}
