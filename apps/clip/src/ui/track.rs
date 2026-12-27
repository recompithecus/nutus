//! The track: the scrubber, the trim, and a selected mark's range. Its two
//! handles belong to the timeline's subject: the trim, or with a mark
//! selected that mark's range, in its ink. Timed marks show as thin bars
//! along the lane's bottom.

use denial_look_gpui::solid;
use denial_markup_kit::doc::Snapshot;
use denial_markup_kit::geom::Rect;
use denial_markup_kit::plan::Item;
use denial_markup_kit::style::ink;
use gpui::{
    AnyElement, BorderStyle, Bounds, Context, Corners, DispatchPhase, Entity, FontWeight, Hitbox, HitboxBehavior, Hsla, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, TouchDragEvent, TouchPhase, Window, canvas, div, point, prelude::*, px, quad, size,
};

use super::app::{Editor, extra, kept};
use super::playback;
use crate::model::{Span, settle};
use crate::plan::lane_of;
use crate::timeline::{Grab, Lane, MIN_SPAN, SNAP_U, bar_rows, clock_tenths, drag_span, drag_trim, readout as readout_words};

/// The lane's drawn height, a handle's width, the playhead's height, u.
const LANE_H: f32 = 32.0;
const HANDLE_W: f32 = 8.0;
const HEAD_H: f32 = 44.0;
/// A redaction's bar: it has no ink.
const REDACT_BAR: u32 = 0xBBB9B5;
/// A press that moved less than this is a tap on the track.
const TAP_TRAVEL: f32 = 4.0;

/// A press on the track that is still down.
pub struct Drag {
    grab: Grab,
    /// The handles' subject is a mark's range, not the trim.
    mark: Option<u64>,
    /// The span when the press began.
    span0: Span,
    before: Snapshot,
    start_x: f32,
    moved: bool,
    /// What the chip over the track says.
    pub word: String,
    /// Where the chip stands, window u.
    pub at: f32,
}

impl Drag {
    /// The picture follows this drag: the playhead, or a handle of the trim.
    pub fn moves_picture(&self) -> bool {
        self.mark.is_none()
    }
}

/// The lane in window u.
fn lane(editor: &Editor) -> Option<Lane> {
    let info = editor.host.info()?;
    let r = lane_of(&editor.plan)?;
    Some(Lane { x: r.x, w: r.w, length: info.length })
}

/// The selected mark, when the handles are its range's: not while
/// cropping or typing.
fn subject(editor: &Editor) -> Option<u64> {
    editor.sel.filter(|_| editor.crop.is_none() && editor.text.is_none())
}

/// Where the handles stand: the mark's range, or the trim.
fn handles(editor: &Editor) -> Span {
    let kept = kept(editor);
    subject(editor).map_or(kept, |id| extra(editor).span(id).unwrap_or(kept))
}

fn set_span(editor: &mut Editor, id: u64, span: Option<Span>) {
    let mut extra = extra(editor);
    match span {
        Some(span) => extra.spans.insert(id, span),
        None => extra.spans.remove(&id),
    };
    extra.put(&mut editor.doc);
}

fn set_trim(editor: &mut Editor, span: Span) {
    let length = editor.host.info().map_or(0.0, |info| info.length);
    let mut extra = extra(editor);
    extra.trim = (span[0] > 0.0 || span[1] < length).then_some(span);
    extra.put(&mut editor.doc);
}

/// A press on the track at `x` (window u).
pub fn press(editor: &mut Editor, x: f32, cx: &mut Context<Editor>) {
    let Some(lane) = lane(editor) else {
        return;
    };
    if editor.host.saving.is_some() || editor.sheet.is_some() {
        return;
    }
    editor.close_pop();
    editor.host.playing = None;
    let span0 = handles(editor);
    let grab = lane.grab_at(span0, x);
    editor.host.drag = Some(Drag { grab, mark: subject(editor), span0, before: editor.doc.snapshot(), start_x: x, moved: false, word: String::new(), at: x });
    if grab == Grab::Playhead {
        scrub(editor, lane, x, cx);
    }
    cx.notify();
}

/// The playhead follows the finger, inside the trim.
fn scrub(editor: &mut Editor, lane: Lane, x: f32, cx: &mut Context<Editor>) {
    let [a, b] = kept(editor);
    let t = lane.t_of(x).clamp(a, b);
    editor.host.playhead = t;
    if let Some(drag) = &mut editor.host.drag {
        // The drag is the trim's kind when no mark's handle is held.
        drag.mark = None;
        drag.at = lane.x_of(t);
        drag.word = readout_words(t, [a, b], None).0;
    }
    show_frame_at(editor, t, cx);
}

fn show_frame_at(editor: &mut Editor, t: f64, cx: &mut Context<Editor>) {
    if let Some(info) = editor.host.info().cloned() {
        playback::preview(editor, info.frame_at(t.min(info.length - 1e-6)), cx);
    }
}

pub fn drag_to(editor: &mut Editor, x: f32, cx: &mut Context<Editor>) {
    let (Some(lane), Some(drag)) = (lane(editor), editor.host.drag.as_mut()) else {
        return;
    };
    if !drag.moved && (x - drag.start_x).abs() < TAP_TRAVEL && drag.grab != Grab::Playhead {
        return;
    }
    drag.moved = true;
    let (grab, mark, span0) = (drag.grab, drag.mark, drag.span0);
    let t = lane.t_of(x);
    match (grab, mark) {
        (Grab::Playhead, _) => scrub(editor, lane, x, cx),
        (_, Some(id)) => {
            let snap = Some((editor.host.playhead, SNAP_U as f64 * lane.per_u()));
            let span = drag_span(span0, grab, t, kept(editor), MIN_SPAN, snap);
            set_span(editor, id, Some(span));
            let word = readout_words(0.0, kept(editor), Some(Some(span))).0;
            say(editor, lane, grab, span, word);
            editor.sync_layer(cx);
        }
        (_, None) => {
            // The picture shows the frame the handle is on; the chip gives
            // the recording's time.
            let span = drag_trim(span0, grab, t, lane.length);
            set_trim(editor, span);
            let on = if grab == Grab::Start { span[0] } else { span[1] };
            editor.host.playhead = on;
            say(editor, lane, grab, span, clock_tenths(on));
            show_frame_at(editor, on, cx);
        }
    }
    cx.notify();
}

fn say(editor: &mut Editor, lane: Lane, grab: Grab, span: Span, word: String) {
    if let Some(drag) = &mut editor.host.drag {
        drag.at = lane.x_of(if grab == Grab::Start { span[0] } else { span[1] });
        drag.word = word;
    }
}

/// The finger lifts: one undo step for a moved handle; a press on a handle
/// that did not move is a tap on the track.
pub fn release(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Some(drag) = editor.host.drag.take() else {
        return;
    };
    let Some(lane) = lane(editor) else {
        return;
    };
    match (drag.grab, drag.mark, drag.moved) {
        (Grab::Playhead, _, _) => {}
        (_, _, false) => {
            let [a, b] = kept(editor);
            editor.host.playhead = lane.t_of(drag.start_x).clamp(a, b);
        }
        (_, Some(id), true) => {
            let span = extra(editor).span(id).and_then(|span| settle(span, kept(editor)));
            set_span(editor, id, span);
            editor.doc.commit(drag.before);
        }
        (_, None, true) => {
            let span = kept(editor);
            let whole = [0.0, lane.length];
            set_trim(editor, settle(span, whole).unwrap_or(whole));
            editor.doc.commit(drag.before);
        }
    }
    let [a, b] = kept(editor);
    editor.host.playhead = editor.host.playhead.clamp(a, b);
    if drag.mark.is_none() {
        editor.host.hold = true;
    }
    playback::rest(editor, cx);
    cx.notify();
}

/// A drag the system took back: as it was before.
pub fn cancel(editor: &mut Editor, cx: &mut Context<Editor>) {
    if let Some(drag) = editor.host.drag.take() {
        editor.doc.restore(drag.before);
        editor.host.hold = true;
        playback::rest(editor, cx);
        cx.notify();
    }
}

/// Shows' rows: Whole clip, From here, Until here ("here" is the
/// playhead). One undo step; the readout, or a chip, says the range.
pub fn pick_shows(editor: &mut Editor, index: usize, cx: &mut Context<Editor>) {
    let Some(id) = editor.sel else {
        return;
    };
    let kept = kept(editor);
    let now = extra(editor).span(id).unwrap_or(kept);
    let here = editor.host.playhead;
    let span = match index {
        0 => None,
        1 => Some([here.min(kept[1] - MIN_SPAN), if now[1] > here + MIN_SPAN { now[1] } else { kept[1] }]),
        _ => Some([if now[0] < here - MIN_SPAN { now[0] } else { kept[0] }, here.max(kept[0] + MIN_SPAN)]),
    };
    let span = span.and_then(|span| settle(span, kept));
    let before = editor.doc.snapshot();
    set_span(editor, id, span);
    editor.doc.commit(before);
    if !editor.plan.has(Item::Time) {
        editor.show_chip(readout_words(0.0, kept, Some(span)).0, false);
    }
    editor.sync_layer(cx);
    cx.notify();
}

/// I and O: the start or the end, of the selected mark's range or of the
/// trim, goes to the playhead.
pub fn edge_to_playhead(editor: &mut Editor, start: bool, cx: &mut Context<Editor>) {
    if subject(editor).is_some() {
        return pick_shows(editor, if start { 1 } else { 2 }, cx);
    }
    let Some(length) = editor.host.info().map(|info| info.length) else {
        return;
    };
    let span = drag_trim(kept(editor), if start { Grab::Start } else { Grab::End }, editor.host.playhead, length);
    let before = editor.doc.snapshot();
    set_trim(editor, span);
    editor.doc.commit(before);
    playback::rest(editor, cx);
    cx.notify();
}

/// The readout beside the track: the time and the clip's length, or the
/// selected mark's range.
pub fn readout(editor: &Editor, r: Rect) -> AnyElement {
    let look = &editor.look;
    let range = subject(editor).map(|id| extra(editor).span(id));
    let (strong, rest) = readout_words(editor.host.playhead, kept(editor), range);
    div()
        .absolute()
        .left(px(r.x))
        .top(px(r.y))
        .w(px(r.w))
        .h(px(r.h))
        .pr(px(10.))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(4.))
        .text_size(px(12.))
        .line_height(px(14.))
        .whitespace_nowrap()
        .text_color(solid(look.palette.secondary))
        // A time is read against the clip's length; a range is the whole word.
        .child(div().when(range.is_none(), |time| time.font_weight(FontWeight::MEDIUM).text_color(solid(look.palette.foreground))).child(strong))
        .child(rest)
        .into_any_element()
}

/// The chip over the track while a handle moves, or while a finger scrubs
/// where the readout is not inline.
pub fn chip(editor: &Editor) -> Option<AnyElement> {
    let drag = editor.host.drag.as_ref()?;
    let track = editor.item_rect(Item::Track)?;
    if drag.word.is_empty() || (drag.grab == Grab::Playhead && editor.plan.has(Item::Time)) {
        return None;
    }
    let above = editor.window_size.1 - track.y + 6.0;
    let width = 120.0;
    let left = (drag.at - width / 2.0).clamp(6.0, (editor.window_size.0 - width - 6.0).max(6.0));
    Some(div().absolute().left(px(left)).w(px(width)).bottom(px(above)).flex().justify_center().child(denial_look_gpui::chip(&editor.look).child(drag.word.clone())).into_any_element())
}

/// What one frame of the track draws.
struct Frame {
    track: Rect,
    lane: Lane,
    kept: Span,
    /// The selected mark's range and its ink.
    range: Option<(Span, u32)>,
    bars: Vec<(Span, usize, u32)>,
    playhead: f64,
    held: Option<Grab>,
    foreground: u32,
}

fn rgb(rgb: u32, alpha: f32) -> Hsla {
    denial_look_gpui::color(rgb, alpha)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w.max(0.0)), px(h.max(0.0))))
}

fn fill(window: &mut Window, bounds: Bounds<Pixels>, radii: Corners<Pixels>, color: Hsla) {
    window.paint_quad(quad(bounds, radii, color, 0.0, gpui::transparent_black(), BorderStyle::default()));
}

fn paint(f: &Frame, window: &mut Window) {
    let mid = f.track.y + f.track.h / 2.0;
    let top = mid - LANE_H / 2.0;
    let lane = f.lane;
    fill(window, rect(lane.x, top, lane.w, LANE_H), Corners::all(px(6.)), rgb(f.foreground, 0.08));
    let (a, b) = (lane.x_of(f.kept[0]), lane.x_of(f.kept[1]));
    fill(window, rect(a, top, b - a, LANE_H), Corners::all(px(0.)), rgb(f.foreground, 0.16));
    let (span, handle_ink) = match f.range {
        Some((span, ink)) => {
            let (a, b) = (lane.x_of(span[0]), lane.x_of(span[1]));
            fill(window, rect(a, top, b - a, LANE_H), Corners::all(px(0.)), rgb(ink, 0.38));
            (span, ink)
        }
        None => (f.kept, f.foreground),
    };
    // The other marks' bars are quiet while one mark's range shows.
    let bar_alpha = if f.range.is_some() { 0.45 } else { 1.0 };
    for (span, row, ink) in &f.bars {
        let (a, b) = (lane.x_of(span[0]), lane.x_of(span[1]));
        fill(window, rect(a, top + LANE_H - 6.0 - *row as f32 * 5.0, (b - a).max(3.0), 3.0), Corners::all(px(1.5)), rgb(*ink, bar_alpha));
    }
    for (grab, at) in [(Grab::Start, span[0]), (Grab::End, span[1])] {
        let x = lane.x_of(at);
        let h = if f.held == Some(grab) { LANE_H * 1.2 } else { LANE_H };
        let (left, radii) = if grab == Grab::Start {
            (x - HANDLE_W, Corners { top_left: px(6.), bottom_left: px(6.), top_right: px(0.), bottom_right: px(0.) })
        } else {
            (x, Corners { top_left: px(0.), bottom_left: px(0.), top_right: px(6.), bottom_right: px(6.) })
        };
        fill(window, rect(left, mid - h / 2.0, HANDLE_W, h), radii, rgb(handle_ink, 1.0));
        fill(window, rect(left + 3.0, mid - 6.0, 2.0, 12.0), Corners::all(px(1.)), rgb(0x000000, 0.55));
    }
    let x = lane.x_of(f.playhead);
    fill(window, rect(x - 1.5, mid - HEAD_H / 2.0 - 0.5, 3.0, HEAD_H + 1.0), Corners::all(px(1.5)), rgb(0x000000, 0.7));
    fill(window, rect(x - 1.0, mid - HEAD_H / 2.0, 2.0, HEAD_H), Corners::all(px(1.)), rgb(0xFFFFFF, 1.0));
    fill(window, rect(x - 4.5, mid - HEAD_H / 2.0 - 3.5, 9.0, 9.0), Corners::all(px(4.5)), rgb(0x000000, 0.7));
    fill(window, rect(x - 4.0, mid - HEAD_H / 2.0 - 3.0, 8.0, 8.0), Corners::all(px(4.)), rgb(0xFFFFFF, 1.0));
}

fn frame(editor: &Editor, track: Rect) -> Option<Frame> {
    let lane = lane(editor)?;
    let extra = extra(editor);
    let kept = kept(editor);
    let subject = subject(editor);
    let ink_of = |id: u64| editor.doc.find(id).map_or(REDACT_BAR, |mark| if mark.is_redact() { REDACT_BAR } else { ink(mark.color) });
    let timed: Vec<(u64, Span)> = editor.doc.marks.iter().filter_map(|mark| Some((mark.id, extra.span(mark.id)?))).collect();
    let rows = bar_rows(&timed.iter().map(|(_, span)| *span).collect::<Vec<_>>());
    Some(Frame {
        track,
        lane,
        kept,
        range: subject.map(|id| (extra.span(id).unwrap_or(kept), ink_of(id))),
        bars: timed.iter().zip(rows).map(|((id, span), row)| (*span, row, ink_of(*id))).collect(),
        playhead: editor.host.playhead,
        held: editor.host.drag.as_ref().map(|drag| drag.grab).filter(|grab| *grab != Grab::Playhead),
        foreground: editor.look.palette.foreground,
    })
}

/// The track in the cell `r` (window u): one hit area a button high.
pub fn element(editor: &Editor, r: Rect, cx: &mut Context<Editor>) -> AnyElement {
    let frame = frame(editor, r);
    let entity = cx.entity();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            if let Some(frame) = &frame {
                paint(frame, window);
            }
            listen(entity, hitbox, window);
        },
    )
    .absolute()
    .left(px(r.x))
    .top(px(r.y))
    .w(px(r.w))
    .h(px(r.h))
    .into_any_element()
}

/// The track's gestures, by pointer and by touch.
fn listen(editor: Entity<Editor>, hitbox: Hitbox, window: &mut Window) {
    let weak = editor.downgrade();
    let (down, moved, up, touch) = (weak.clone(), weak.clone(), weak.clone(), weak);
    let (h1, h2) = (hitbox.clone(), hitbox);
    let x = |position: gpui::Point<Pixels>| f32::from(position.x);
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !h1.is_hovered(window) || window.last_input_was_touch() || e.button != MouseButton::Left {
            return;
        }
        let _ = down.update(cx, |editor, cx| press(editor, x(e.position), cx));
        cx.stop_propagation();
    });
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || window.last_input_was_touch() || e.pressed_button.is_none() {
            return;
        }
        let _ = moved.update(cx, |editor, cx| drag_to(editor, x(e.position), cx));
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || window.last_input_was_touch() {
            return;
        }
        let _ = up.update(cx, release);
    });
    window.on_mouse_event(move |e: &TouchDragEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let started = e.phase == TouchPhase::Started;
        if started && !h2.is_hovered(window) {
            return;
        }
        let claimed = touch
            .update(cx, |editor, cx| {
                if !started && editor.host.drag.is_none() {
                    return false;
                }
                match e.phase {
                    TouchPhase::Started => press(editor, x(e.position), cx),
                    TouchPhase::Moved => drag_to(editor, x(e.position), cx),
                    TouchPhase::Ended => release(editor, cx),
                    // A second finger ends the drag where it is.
                    TouchPhase::Cancelled if editor.host.drag.as_ref().is_some_and(|drag| drag.moved) => editor.taken_by(release, cancel, cx),
                    TouchPhase::Cancelled => cancel(editor, cx),
                }
                true
            })
            .unwrap_or(false);
        if claimed && started {
            window.prevent_default();
        }
    });
}
