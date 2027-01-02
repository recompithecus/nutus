//! The canvas element: the tiles under the view, what is drawn live, the
//! selection and its handles, crop's overlay, the caret, and the gestures
//! it takes. The chrome occludes it, so its buttons keep their taps.

use std::sync::Arc;
use std::time::Instant;

use denial_look::motion::APPEAR_FROM;
use denial_look::{ease_in, ease_out_back};
use gpui::{
    BorderStyle, Bounds, ContentMask, Corners, CursorStyle, DispatchPhase, ElementInputHandler, Entity,
    FocusHandle, Hitbox, HitboxBehavior, LineCap, LineJoin, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PathBuilder, PathStyle, PinchEvent, Pixels, RenderImage, ScrollEvent, StrokeOptions, TouchDragEvent, TouchPhase,
    Window, canvas, fill, outline, prelude::*, px, quad,
};

use super::host::Host;
use super::editor::{Editor, Source};
use super::input::Scroll;
use super::live::{Scene, bounds, caret_ink, hsla, paint_mark, pt};
use crate::doc::Mark;
use crate::font::Font;
use crate::geom::Rect;
use crate::marks;
use crate::style::Tool;
use crate::text::Glyphs;
use crate::view::View;

/// Everything one frame of the canvas draws, taken from the editor.
pub struct Frame {
    canvas: Rect,
    view: View,
    tiles: Vec<(Rect, Arc<RenderImage>)>,
    /// A picture over the whole image, under the tiles.
    backdrop: Option<Arc<RenderImage>>,
    /// The output's rect: the crop, or the whole image.
    out: Rect,
    full: Rect,
    live: Vec<Mark>,
    /// The selected mark while it does not show now: drawn at 35 %.
    ghost: Option<Mark>,
    vanish: Option<(Mark, f32)>,
    crop: Option<Rect>,
    selection: Option<(Mark, f32)>,
    hover: Option<Mark>,
    caret: Option<(Rect, u32)>,
    text: Option<Bounds<Pixels>>,
    font: Option<Arc<Font>>,
    glyphs: Arc<dyn Glyphs + Send + Sync>,
    img_w: f32,
    morph: f32,
    preview: Option<(Rect, Arc<RenderImage>)>,
    /// Auto-redact's finds: each box, and whether it stays hidden.
    finds: Vec<(Rect, bool)>,
    find_previews: Vec<(Rect, Arc<RenderImage>)>,
    cursor: CursorStyle,
    position: Option<f32>,
    edge: u32,
    edge_alpha: f32,
}

impl<H: Host> Editor<H> {
    /// The canvas's frame; `device` is device pixels per u.
    pub fn frame(&self, now: Instant, device: f32) -> Frame {
        let view = self.view_at(now);
        let selection = self.selected().filter(|_| self.text.is_none() && self.gesture.is_none()).map(|mark| {
            let t = self.appear.map_or(1.0, |tween| tween.progress(now));
            (mark.clone(), APPEAR_FROM + (1.0 - APPEAR_FROM) * ease_out_back(t))
        });
        let caret = self.caret_rect().filter(|_| self.blink_visible(now)).and_then(|(at, h)| {
            let mark = self.doc.find(self.text.as_ref()?.id)?;
            let size = h / 1.25;
            let w = (size * 0.08).max(2.0 / view.s);
            let r = Rect::new(at[0] - w / 2.0, at[1] + h * 0.08, w, h * 0.84);
            Some((view.rect_to_u(&r), caret_ink(mark)))
        });
        let cursor = match (&self.crop, self.tool) {
            (Some(_), _) => CursorStyle::Arrow,
            (None, Tool::Text) => CursorStyle::IBeam,
            _ if self.space => CursorStyle::OpenHand,
            _ if self.hover.is_some() => CursorStyle::PointingHand,
            _ => CursorStyle::Crosshair,
        };
        let out = self.doc.out_rect();
        let moving = H::moving(self);
        let tall = out.h * view.s > self.canvas_rect().h + 1.0;
        let zooming = self.zoom_chip.as_ref().is_some_and(|chip| super::chips::visible(chip, now, &self.look));
        Frame {
            canvas: self.canvas_rect(),
            view,
            backdrop: H::backdrop(self),
            tiles: self
                .layer
                .as_ref()
                .filter(|_| !moving)
                .map(|layer| layer.tiles(view.s * device).map(|tile| (tile.rect, tile.image)).collect())
                .unwrap_or_default(),
            out,
            full: self.doc.full(),
            live: if moving { Vec::new() } else { self.live_marks() },
            ghost: self
                .selected()
                .filter(|mark| !H::shown(self, mark) && self.lifted.as_ref().is_none_or(|lifted| lifted.id != mark.id))
                .filter(|mark| self.text.as_ref().is_none_or(|text| text.id != mark.id))
                .cloned(),
            vanish: self.vanish.as_ref().filter(|(_, t)| t.running(now)).map(|(m, t)| (m.clone(), t.progress(now))),
            crop: self.crop.as_ref().map(|crop| crop.rect),
            selection,
            hover: self.hover.filter(|id| Some(*id) != self.sel).and_then(|id| self.doc.find(id).cloned()),
            caret,
            text: self.text_bounds(),
            font: self.font.clone(),
            glyphs: self.glyphs(),
            img_w: self.doc.width as f32,
            morph: self.straighten_progress(now),
            preview: self.preview.clone(),
            finds: self.find_boxes(),
            find_previews: self.find_previews.clone(),
            cursor,
            position: (tall && zooming).then(|| {
                let c = self.canvas_rect();
                ((c.y - (view.y + out.y * view.s)) / (out.h * view.s)).clamp(0.0, 1.0)
            }),
            edge: self.look.palette.foreground,
            edge_alpha: self.look.palette.edge_alpha,
        }
    }
}

/// The canvas: paints `frame` and sends its gestures to `editor`.
pub fn canvas_element<H: Host>(frame: Frame, editor: Entity<Editor<H>>, focus: FocusHandle) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, cx| {
            window.set_cursor_style(frame.cursor, &hitbox);
            paint(&frame, window);
            if let Some(text) = frame.text {
                window.handle_input(&focus, ElementInputHandler::new(text, editor.clone()), cx);
            }
            listen(editor, hitbox, window);
        },
    )
    .absolute()
    .size_full()
}

fn paint(f: &Frame, window: &mut Window) {
    let canvas = bounds(f.canvas);
    window.with_content_mask(Some(ContentMask { bounds: canvas }), |window| {
        let shown = if f.crop.is_some() { f.full } else { f.out };
        let shown_u = bounds(f.view.rect_to_u(&shown));
        window.with_content_mask(Some(ContentMask { bounds: shown_u }), |window| {
            if let Some(image) = &f.backdrop {
                let at = bounds(f.view.rect_to_u(&f.full));
                let _ = window.paint_image(at, at, Corners::default(), image.clone(), 0, false);
            }
            for (rect, image) in &f.tiles {
                let at = bounds(f.view.rect_to_u(rect));
                let _ = window.paint_image(at, at, Corners::default(), image.clone(), 0, false);
            }
            let scene = Scene {
                view: f.view,
                font: f.font.as_ref(),
                glyphs: f.glyphs.as_ref(),
                img_w: f.img_w,
                morph: f.morph,
                preview: f.preview.clone(),
                alpha: 1.0,
            };
            if let Some(mark) = &f.ghost {
                paint_mark(window, mark, &Scene { alpha: 0.35, preview: None, ..scene.clone() });
            }
            for mark in &f.live {
                paint_mark(window, mark, &scene);
            }
            if let Some((mark, t)) = &f.vanish {
                // A deleted mark shrinks to 0.35 and fades as it goes.
                let t = ease_in(*t);
                let centre = f.view.to_u(marks::bounds(mark, f.img_w, f.glyphs.as_ref()).centre());
                let view = f.view.zoom_about(f.view.s * (1.0 - 0.65 * t), centre);
                paint_mark(window, mark, &Scene { view, alpha: 1.0 - t, preview: None, ..scene });
            }
            if let Some((r, rgb)) = f.caret {
                window.paint_quad(fill(bounds(r), hsla(rgb, 1.0)));
            }
            for (rect, image) in &f.find_previews {
                let at = bounds(f.view.rect_to_u(rect));
                let _ = window.paint_image(at, at, Corners::default(), image.clone(), 0, false);
            }
        });
        paint_finds(window, f);
        // The image's bounds, so a dark capture reads on the backing.
        let edge = f.view.rect_to_u(&shown).outset(0.25);
        window.paint_quad(outline(bounds(edge), hsla(f.edge, f.edge_alpha), BorderStyle::default()));
        if let Some(crop) = f.crop {
            paint_crop(window, f, crop);
        }
        if let Some(mark) = &f.hover {
            let r = f.view.rect_to_u(&marks::bounds(mark, f.img_w, f.glyphs.as_ref())).outset(2.0);
            window.paint_quad(outline(bounds(r), hsla(0xFFFFFF, 0.5), BorderStyle::default()));
        }
        if let Some((mark, scale)) = &f.selection {
            paint_selection(window, f, mark, *scale);
        }
        if let Some(at) = f.position {
            paint_position(window, f, at);
        }
    });
}

/// Auto-redact's finds: a hidden one with a solid white edge over its
/// redaction, a kept one with a faint dashed edge over its own pixels.
fn paint_finds(window: &mut Window, f: &Frame) {
    for (rect, on) in &f.finds {
        let r = f.view.rect_to_u(rect).outset(1.0);
        let corners = [pt([r.x, r.y]), pt([r.right(), r.y]), pt([r.right(), r.bottom()]), pt([r.x, r.bottom()])];
        let (mut path, alpha) = if *on { (PathBuilder::stroke(px(1.5)), 0.92) } else { (dashed(1.0), 0.6) };
        path.add_polygon(&corners, true);
        if let Ok(path) = path.build() {
            window.paint_path(path, hsla(0xFFFFFF, alpha));
        }
    }
}

fn dashed(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).dash_array(&[px(4.), px(3.)])
}

fn paint_selection(window: &mut Window, f: &Frame, mark: &Mark, scale: f32) {
    use crate::doc::Shape;
    if matches!(mark.shape, Shape::Pen { .. } | Shape::Marker { .. } | Shape::Text { .. }) {
        let r = f.view.rect_to_u(&marks::bounds(mark, f.img_w, f.glyphs.as_ref())).outset(marks::outline_gap(mark));
        let mut path = dashed(1.0);
        path.add_polygon(&[pt([r.x, r.y]), pt([r.right(), r.y]), pt([r.right(), r.bottom()]), pt([r.x, r.bottom()])], true);
        if let Ok(path) = path.build() {
            window.paint_path(path, hsla(0xFFFFFF, 0.7));
        }
    }
    for (handle, at) in marks::handles(mark, f.img_w, f.glyphs.as_ref()) {
        let [x, y] = f.view.to_u(at);
        let [dx, dy] = marks::handle_offset(mark, handle);
        dot(window, [x + dx, y + dy], marks::HANDLE_RADIUS * scale);
    }
}

/// A handle: a white dot with a dark ring.
fn dot(window: &mut Window, c: [f32; 2], r: f32) {
    for (radius, rgb, alpha) in [(r + 1.0, 0x000000, 0.55), (r, 0xFFFFFF, 1.0)] {
        let b = bounds(Rect::new(c[0] - radius, c[1] - radius, 2.0 * radius, 2.0 * radius));
        window.paint_quad(quad(b, Corners::all(px(radius)), hsla(rgb, alpha), 0.0, hsla(0, 0.0), BorderStyle::default()));
    }
}

/// Crop: black at 0.60 outside, L-brackets at the corners and ticks on
/// the edges, 3 u white over a dark outline.
fn paint_crop(window: &mut Window, f: &Frame, crop: Rect) {
    let c = f.canvas;
    let r = f.view.rect_to_u(&crop.norm());
    let dim = hsla(0x000000, 0.6);
    for piece in [
        Rect::new(c.x, c.y, c.w, (r.y - c.y).max(0.0)),
        Rect::new(c.x, r.bottom(), c.w, (c.bottom() - r.bottom()).max(0.0)),
        Rect::new(c.x, r.y, (r.x - c.x).max(0.0), r.h),
        Rect::new(r.right(), r.y, (c.right() - r.right()).max(0.0), r.h),
    ] {
        window.paint_quad(fill(bounds(piece), dim));
    }
    window.paint_quad(outline(bounds(r), hsla(0xFFFFFF, 0.35), BorderStyle::default()));
    let l = 20.0f32.min(r.w / 2.0).min(r.h / 2.0);
    let t = 12.0f32.min(r.w / 4.0).min(r.h / 4.0);
    let marks_path = |width: f32| {
        let mut b = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: width,
            line_cap: LineCap::Square,
            line_join: LineJoin::Miter,
            miter_limit: 4.0,
        }));
        for (x, y, dx, dy) in [(r.x, r.y, 1.0, 1.0), (r.right(), r.y, -1.0, 1.0), (r.right(), r.bottom(), -1.0, -1.0), (r.x, r.bottom(), 1.0, -1.0)] {
            b.move_to(pt([x + dx * l, y]));
            b.line_to(pt([x, y]));
            b.line_to(pt([x, y + dy * l]));
        }
        let [cx, cy] = r.centre();
        for (a, z) in [([cx - t, r.y], [cx + t, r.y]), ([cx - t, r.bottom()], [cx + t, r.bottom()]), ([r.x, cy - t], [r.x, cy + t]), ([r.right(), cy - t], [r.right(), cy + t])] {
            b.move_to(pt(a));
            b.line_to(pt(z));
        }
        b.build()
    };
    if let Ok(path) = marks_path(5.0) {
        window.paint_path(path, hsla(0x000000, 0.6));
    }
    if let Ok(path) = marks_path(3.0) {
        window.paint_path(path, hsla(0xFFFFFF, 1.0));
    }
}

/// Where a long capture is: a 4 u bar inside the canvas's right edge while
/// it moves. Not draggable: it sits by the Back strip.
fn paint_position(window: &mut Window, f: &Frame, at: f32) {
    let c = f.canvas;
    let shown = (c.h / (f.out.h * f.view.s)).min(1.0);
    let h = (c.h * shown).max(24.0);
    let y = c.y + (c.h - h).min(at * c.h).max(0.0);
    let b = bounds(Rect::new(c.right() - 8.0, y, 4.0, h));
    window.paint_quad(quad(b, Corners::all(px(2.)), hsla(0xF2F1EF, 0.45), 0.0, hsla(0, 0.0), BorderStyle::default()));
}

fn at(position: gpui::Point<Pixels>) -> [f32; 2] {
    [f32::from(position.x), f32::from(position.y)]
}

/// The canvas's gestures: the pointer, a claimed one-finger touch drag,
/// the wheel and a pinch; with a GPUI that recognises them, two fingers'
/// pan and pinch.
fn listen<H: Host>(editor: Entity<Editor<H>>, hitbox: Hitbox, window: &mut Window) {
    let weak = editor.downgrade();
    let (down, moved, up, touch, wheel, pinch) = (weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak);
    let (h1, h2, h3, h4) = (hitbox.clone(), hitbox.clone(), hitbox.clone(), hitbox);
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        // A touch's tap arrives as a press too; the touch drag has it.
        if phase != DispatchPhase::Bubble || !h1.is_hovered(window) || window.last_input_was_touch() {
            return;
        }
        let _ = down.update(cx, |editor, cx| editor.press(at(e.position), e.button, Source::Pointer, cx));
    });
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || window.last_input_was_touch() {
            return;
        }
        let hovered = h2.is_hovered(window);
        let _ = moved.update(cx, |editor, cx| {
            let pointer = editor.gesture.as_ref().is_some_and(|g| g.source == Source::Pointer);
            if pointer && e.pressed_button.is_some() {
                editor.drag_to(at(e.position), e.modifiers, cx);
            } else if editor.gesture.is_none() {
                editor.hover_at(hovered.then(|| at(e.position)), cx);
            }
        });
    });
    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || window.last_input_was_touch() {
            return;
        }
        let _ = up.update(cx, |editor, cx| {
            if editor.gesture.as_ref().is_some_and(|g| g.source == Source::Pointer) && e.button != MouseButton::Right {
                editor.release(at(e.position), cx);
            }
        });
    });
    window.on_mouse_event(move |e: &TouchDragEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || (e.phase == TouchPhase::Started && !h3.is_hovered(window)) {
            return;
        }
        let claimed = touch
            .update(cx, |editor, cx| match e.phase {
                TouchPhase::Started => {
                    editor.press(at(e.position), MouseButton::Left, Source::Touch, cx);
                    true
                }
                TouchPhase::Moved => {
                    editor.drag_to(at(e.position), gpui::Modifiers::default(), cx);
                    true
                }
                TouchPhase::Ended => {
                    editor.release(at(e.position), cx);
                    true
                }
                TouchPhase::Cancelled => editor.abort_gesture(cx),
            })
            .unwrap_or(false);
        if claimed && e.phase == TouchPhase::Started {
            window.prevent_default();
        }
    });
    window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !h4.is_hovered(window) {
            return;
        }
        let delta = e.delta.pixel_delta(px(16.));
        let _ = wheel.update(cx, |editor, cx| {
            let scroll = Scroll::of(e.source, e.touch_phase, editor.fingers);
            editor.wheel(at(e.position), [f32::from(delta.x), f32::from(delta.y)], e.modifiers, scroll, cx)
        });
    });
    window.on_mouse_event(move |e: &PinchEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let ended = matches!(e.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let _ = pinch.update(cx, |editor, cx| editor.pinch(at(e.position), e.delta, ended, cx));
    });
}
