//! Marks as geometry: their bounds, what a tap hits, their handles and how
//! a handle reshapes them. Image pixels throughout.

use crate::doc::{Mark, Shape};
use crate::geom::{Constrain, Handle, Pt, Rect, drag_rect, seg_dist, snap15};
use crate::text::{Glyphs, Spec, TextBox, text_box};

/// What a mark's halo adds around it, in capture lp: offset 1, blur 3.
pub const HALO_REACH_LP: f32 = 5.5;

/// An arrow's head: its length and half its width.
pub fn arrow_head(width: f32) -> (f32, f32) {
    let length = (4.5 * width).max(12.0);
    (length, length * 0.42)
}

/// A text mark's layout spec, when `mark` is text.
pub fn text_spec(mark: &Mark) -> Option<Spec<'_>> {
    match &mark.shape {
        Shape::Text { x, y, text, size, label, fixed_w } => {
            Some(Spec { text, x: *x, y: *y, size: *size, label: *label, fixed_w: *fixed_w })
        }
        _ => None,
    }
}

pub fn text_of(mark: &Mark, img_w: f32, glyphs: &dyn Glyphs) -> Option<TextBox> {
    text_spec(mark).map(|spec| text_box(&spec, img_w, glyphs))
}

/// The points of a stroke as drawn: the chord alone once straightened.
pub fn stroke_points(pts: &[Pt], straight: bool) -> Vec<Pt> {
    match (straight, pts.first(), pts.last()) {
        (true, Some(&a), Some(&b)) => vec![a, b],
        _ => pts.to_vec(),
    }
}

/// The ink's extent, without the halo.
pub fn bounds(mark: &Mark, img_w: f32, glyphs: &dyn Glyphs) -> Rect {
    match &mark.shape {
        Shape::Pen { pts, width, straight } | Shape::Marker { pts, width, straight } => {
            let pts = stroke_points(pts, *straight);
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in &pts {
                (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
            }
            if pts.is_empty() {
                return Rect::default();
            }
            Rect::new(x0, y0, x1 - x0, y1 - y0).outset(width / 2.0)
        }
        Shape::Arrow { a, b, width } => {
            let (_, half) = arrow_head(*width);
            Rect::from_corners([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])])
                .outset(half.max(width / 2.0))
        }
        Shape::Text { .. } => text_of(mark, img_w, glyphs).map_or_else(Rect::default, |b| Rect::new(b.x, b.y, b.w, b.h)),
        Shape::Box { rect, width, filled } => {
            let r = rect.norm();
            if *filled { r } else { r.outset(width / 2.0) }
        }
        Shape::Redact { rect, .. } => rect.norm(),
    }
}

/// Every pixel a mark can change when drawn with its halo at `px_per_lp`.
pub fn reach(mark: &Mark, img_w: f32, glyphs: &dyn Glyphs, px_per_lp: f32) -> Rect {
    let ink = bounds(mark, img_w, glyphs);
    if mark.is_redact() { ink.outset(1.0) } else { ink.outset(HALO_REACH_LP * px_per_lp + 2.0) }
}

/// Does `p` hit the mark within `tol` image px?
pub fn hits(mark: &Mark, p: Pt, tol: f32, img_w: f32, glyphs: &dyn Glyphs) -> bool {
    match &mark.shape {
        Shape::Pen { pts, width, straight } | Shape::Marker { pts, width, straight } => {
            let pts = stroke_points(pts, *straight);
            let reach = width / 2.0 + tol;
            match pts.as_slice() {
                [] => false,
                [only] => crate::geom::dist(p, *only) <= reach,
                _ => pts.windows(2).any(|pair| seg_dist(p, pair[0], pair[1]) <= reach),
            }
        }
        Shape::Arrow { a, b, width } => seg_dist(p, *a, *b) <= width / 2.0 + tol + 2.0,
        Shape::Box { rect, width, filled } => {
            let r = rect.norm();
            if !r.outset(tol).contains(p) {
                return false;
            }
            let edge = width / 2.0 + tol;
            *filled || p[0] <= r.x + edge || p[0] >= r.right() - edge || p[1] <= r.y + edge || p[1] >= r.bottom() - edge
        }
        Shape::Text { .. } => bounds(mark, img_w, glyphs).outset(tol).contains(p),
        Shape::Redact { rect, .. } => rect.norm().outset(tol).contains(p),
    }
}

/// The topmost mark under `p`.
pub fn hit_test<'a>(marks: &'a [Mark], p: Pt, tol: f32, img_w: f32, glyphs: &dyn Glyphs) -> Option<&'a Mark> {
    marks.iter().rev().find(|mark| hits(mark, p, tol, img_w, glyphs))
}

/// A handle on a selected mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkHandle {
    Rect(Handle),
    ArrowTail,
    ArrowHead,
    /// A text box's right edge: sets a fixed width.
    TextWidth,
}

/// A handle's dot: its radius, u, inside a 1 u ring.
pub const HANDLE_RADIUS: f32 = 5.0;

/// How far a selection outline stands off the mark, u. A text mark's
/// stands off as far as a handle's dot and ring reach, so the width handle
/// on its edge never covers the text.
pub fn outline_gap(mark: &Mark) -> f32 {
    if matches!(mark.shape, Shape::Text { .. }) { HANDLE_RADIUS + 1.0 } else { 3.0 }
}

/// Where `handle` shows and is grabbed, in u off its point: the text width
/// handle on the outline, right of the box.
pub fn handle_offset(mark: &Mark, handle: MarkHandle) -> Pt {
    if handle == MarkHandle::TextWidth { [outline_gap(mark), 0.0] } else { [0.0, 0.0] }
}

pub fn handles(mark: &Mark, img_w: f32, glyphs: &dyn Glyphs) -> Vec<(MarkHandle, Pt)> {
    match &mark.shape {
        Shape::Arrow { a, b, .. } => vec![(MarkHandle::ArrowTail, *a), (MarkHandle::ArrowHead, *b)],
        Shape::Text { .. } => text_of(mark, img_w, glyphs)
            .map(|b| vec![(MarkHandle::TextWidth, [b.x + b.w, b.y + b.h / 2.0])])
            .unwrap_or_default(),
        Shape::Box { rect, .. } | Shape::Redact { rect, .. } => {
            let r = rect.norm();
            Handle::ALL.iter().map(|&handle| (MarkHandle::Rect(handle), handle.at(&r))).collect()
        }
        _ => Vec::new(),
    }
}

/// `m0` reshaped by `handle` dragged to `p`. Shift snaps an arrow to 15°
/// and keeps a rectangle square; Alt grows it about its centre.
pub fn reshape(m0: &Mark, handle: MarkHandle, p: Pt, constrain: Constrain) -> Mark {
    let mut mark = m0.clone();
    match (&mut mark.shape, handle) {
        (Shape::Arrow { a, b, .. }, MarkHandle::ArrowTail) => *a = if constrain.square { snap15(*b, p) } else { p },
        (Shape::Arrow { a, b, .. }, MarkHandle::ArrowHead) => *b = if constrain.square { snap15(*a, p) } else { p },
        (Shape::Text { x, size, fixed_w, .. }, MarkHandle::TextWidth) => *fixed_w = Some((p[0] - *x).max(*size * 2.0)),
        (Shape::Box { rect, .. } | Shape::Redact { rect, .. }, MarkHandle::Rect(handle)) => {
            *rect = drag_rect(&rect.norm(), handle, p, constrain);
        }
        _ => {}
    }
    mark
}

/// A mark too small to keep, as a tap that drew a dot of a box would make:
/// shorter or thinner than `min` image px.
pub fn too_small(mark: &Mark, min: f32) -> bool {
    match &mark.shape {
        Shape::Arrow { a, b, .. } => crate::geom::dist(*a, *b) < min * 1.5,
        Shape::Box { rect, .. } | Shape::Redact { rect, .. } => rect.w.abs().min(rect.h.abs()) < min,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::RedactMode;

    struct Mono;
    impl Glyphs for Mono {
        fn advance(&self, _: char, size: f32) -> f32 {
            size / 2.0
        }
    }

    fn mark(id: u64, shape: Shape) -> Mark {
        Mark { id, color: 0, shape }
    }

    #[test]
    fn a_stroke_is_hit_near_its_line_only() {
        let pen = mark(1, Shape::Pen { pts: vec![[0.0, 0.0], [100.0, 0.0]], width: 4.0, straight: false });
        assert!(hits(&pen, [50.0, 7.0], 6.0, 1000.0, &Mono));
        assert!(!hits(&pen, [50.0, 9.0], 6.0, 1000.0, &Mono));
        assert!(!hits(&pen, [110.0, 0.0], 6.0, 1000.0, &Mono));
    }

    #[test]
    fn an_outline_box_is_hit_on_its_edge_and_a_filled_one_inside() {
        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        let outline = mark(1, Shape::Box { rect, width: 4.0, filled: false });
        let filled = mark(2, Shape::Box { rect, width: 4.0, filled: true });
        assert!(hits(&outline, [1.0, 50.0], 6.0, 1000.0, &Mono));
        assert!(!hits(&outline, [50.0, 50.0], 6.0, 1000.0, &Mono));
        assert!(hits(&filled, [50.0, 50.0], 6.0, 1000.0, &Mono));
    }

    #[test]
    fn the_topmost_mark_wins() {
        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        let marks = vec![
            mark(1, Shape::Redact { rect, mode: RedactMode::Pixelate, strength: 1 }),
            mark(2, Shape::Box { rect, width: 4.0, filled: true }),
        ];
        assert_eq!(hit_test(&marks, [50.0, 50.0], 0.0, 1000.0, &Mono).map(|m| m.id), Some(2));
        assert_eq!(hit_test(&marks, [150.0, 50.0], 0.0, 1000.0, &Mono).map(|m| m.id), None);
    }

    #[test]
    fn handles_reshape_their_mark() {
        let arrow = mark(1, Shape::Arrow { a: [0.0, 0.0], b: [100.0, 0.0], width: 4.0 });
        let moved = reshape(&arrow, MarkHandle::ArrowHead, [50.0, 52.0], Constrain::default());
        assert_eq!(moved.shape, Shape::Arrow { a: [0.0, 0.0], b: [50.0, 52.0], width: 4.0 });
        let rect = mark(2, Shape::Redact { rect: Rect::new(0.0, 0.0, 10.0, 10.0), mode: RedactMode::Blur, strength: 0 });
        assert_eq!(handles(&rect, 100.0, &Mono).len(), 8);
        let grown = reshape(&rect, MarkHandle::Rect(Handle::SE), [30.0, 20.0], Constrain::default());
        let Shape::Redact { rect, .. } = grown.shape else { panic!() };
        assert_eq!(rect, Rect::new(0.0, 0.0, 30.0, 20.0));
        let text = mark(3, Shape::Text { x: 10.0, y: 0.0, text: "hi".into(), size: 20.0, label: false, fixed_w: None });
        let fixed = reshape(&text, MarkHandle::TextWidth, [15.0, 0.0], Constrain::default());
        let Shape::Text { fixed_w, .. } = fixed.shape else { panic!() };
        assert_eq!(fixed_w, Some(40.0));
    }

    #[test]
    fn the_width_handle_never_covers_the_text() {
        // "Too bright at night" as a label, shown at 0.38 u per image px.
        let label = mark(4, Shape::Text { x: 543.0, y: 2200.0, text: "Too bright at night".into(), size: 54.0, label: true, fixed_w: None });
        let b = text_of(&label, 1216.0, &Mono).expect("a text box");
        let v = crate::view::View { s: 0.38, x: -10.0, y: -400.0 };
        let [(handle, at)] = handles(&label, 1216.0, &Mono)[..] else { panic!("one handle") };
        let dot = v.to_u(at)[0] + handle_offset(&label, handle)[0];
        let text_right = v.to_u([b.x + b.w, 0.0])[0];
        assert!(dot - (HANDLE_RADIUS + 1.0) >= text_right - 1e-3, "the dot's ring starts right of the box");
        // It sits on the outline, which encloses the box.
        let outline = v.rect_to_u(&bounds(&label, 1216.0, &Mono)).outset(outline_gap(&label));
        assert!((outline.right() - dot).abs() < 1e-3);
        assert_eq!(handle_offset(&mark(5, Shape::Arrow { a: [0.0, 0.0], b: [9.0, 9.0], width: 2.0 }), MarkHandle::ArrowHead), [0.0, 0.0]);
    }

    #[test]
    fn a_straightened_stroke_is_its_chord() {
        let pen = mark(1, Shape::Pen { pts: vec![[0.0, 0.0], [50.0, 80.0], [100.0, 0.0]], width: 2.0, straight: true });
        assert!(hits(&pen, [50.0, 0.0], 2.0, 1000.0, &Mono));
        assert_eq!(bounds(&pen, 1000.0, &Mono), Rect::new(-1.0, -1.0, 102.0, 2.0));
    }
}
