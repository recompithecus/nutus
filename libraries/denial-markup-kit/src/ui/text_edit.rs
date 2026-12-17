//! Text marks, typed in place on the canvas: no mirror field. The editor is
//! the input method's handler while a text is typed, so Denial's on-screen
//! keyboard shows. The keyboard's arrival moves the view so the caret's line
//! sits mid-canvas, the text at least 16 u tall.

use std::ops::Range;
use std::time::Instant;

use denial_look_gpui::motion::Blink;
use gpui::{Bounds, Context, EntityInputHandler, Keystroke, Pixels, UTF16Selection, Window, point, px, size};

use super::host::Host;
use super::editor::Editor;
use crate::doc::{Mark, Shape, Snapshot};
use crate::geom::Pt;
use crate::marks::{text_of, text_spec};
use crate::style;
use crate::text::{self, metrics};
use crate::view::View;

/// The text is read at least this tall while typed, u.
const MIN_EM: f32 = 16.0;
/// Typed steps kept for the keyboard's own undo.
const TEXT_UNDO: usize = 200;

pub struct TextSession {
    pub id: u64,
    before: Snapshot,
    is_new: bool,
    /// The caret and the selection's other end, bytes.
    pub caret: usize,
    pub anchor: usize,
    marked: Option<Range<usize>>,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    pub blink: Blink,
    view_before: View,
    fitted_before: bool,
    line: usize,
}

impl TextSession {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn to_utf16(text: &str, offset: usize) -> usize {
    utf16_len(&text[..offset.min(text.len())])
}

fn from_utf16(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= offset {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn prev_boundary(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next_boundary(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(text.len(), |c| at + c.len_utf8())
}

impl<H: Host> Editor<H> {
    /// A tap with Text on empty canvas: a box there, and typing starts.
    pub fn start_text(&mut self, at: Pt, cx: &mut Context<Self>) {
        let (color, step, label) = self.styles.text;
        let size = style::TEXT_SIZES[step] * self.px_per_lp();
        let out = self.doc.out_rect();
        let (line_height, _, _) = metrics(size, label);
        let x = at[0].max(out.x + 4.0).min(out.right() - 12.0 - size * 2.0).max(out.x);
        let id = self.doc.new_id();
        let mark = Mark { id, color, shape: Shape::Text { x, y: at[1] - line_height / 2.0, text: String::new(), size, label, fixed_w: None } };
        let before = self.doc.snapshot();
        self.doc.marks.push(mark);
        self.doc.touch();
        self.begin_edit(id, before, true, None, cx);
    }

    /// A tap on a selected text mark, Enter or a double click: edit it.
    pub fn edit_text(&mut self, id: u64, at: Option<Pt>, cx: &mut Context<Self>) {
        let before = self.doc.snapshot();
        self.begin_edit(id, before, false, at, cx);
    }

    fn begin_edit(&mut self, id: u64, before: Snapshot, is_new: bool, at: Option<Pt>, cx: &mut Context<Self>) {
        let Some(text0) = self.doc.find(id).and_then(|m| text_spec(m).map(|s| s.text.len())) else {
            return;
        };
        self.close_pop();
        self.sel = None;
        let caret = text0;
        self.text = Some(TextSession {
            id,
            before,
            is_new,
            caret,
            anchor: caret,
            marked: None,
            undo: Vec::new(),
            redo: Vec::new(),
            blink: Blink::default(),
            view_before: self.view,
            fitted_before: self.fitted,
            line: 0,
        });
        if let Some(at) = at {
            self.place_caret(at, cx);
        }
        self.sync_layer(cx);
        self.caret_view(true);
        cx.notify();
    }

    /// Ends the edit: one undo step for the session; an empty box goes.
    pub fn end_text(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.text.take() else {
            return;
        };
        let mark = self.doc.find(session.id).cloned();
        let text = mark.as_ref().and_then(|m| text_spec(m).map(|s| s.text.to_owned())).unwrap_or_default();
        if text.trim().is_empty() {
            self.doc.remove(session.id);
            if !session.is_new {
                self.doc.commit(session.before);
            }
        } else if session.is_new || mark.is_some_and(|m| Some(&m) != session.before.marks.iter().find(|b| b.id == session.id)) {
            self.doc.commit(session.before);
            self.select(Some(session.id));
        } else {
            self.doc.touch();
        }
        self.fitted = session.fitted_before;
        let back = if session.fitted_before { None } else { Some(self.clamp(session.view_before)) };
        self.sync_layer(cx);
        // Field mode ends: the layout comes back on the next frame, then the
        // view returns to the fit or to where it was.
        self.after_text = Some(back);
        cx.notify();
    }

    /// The text being typed, and its spec's box.
    fn session_text(&self) -> Option<(String, crate::text::TextBox)> {
        let session = self.text.as_ref()?;
        let mark = self.doc.find(session.id)?;
        let glyphs = self.glyphs();
        let b = text_of(mark, self.doc.width as f32, glyphs.as_ref())?;
        Some((text_spec(mark)?.text.to_owned(), b))
    }

    pub fn text_box_contains(&self, p: Pt) -> bool {
        self.session_text().is_some_and(|(_, b)| p[0] >= b.x && p[0] <= b.x + b.w && p[1] >= b.y && p[1] <= b.y + b.h)
    }

    pub fn place_caret(&mut self, p: Pt, cx: &mut Context<Self>) {
        let Some(session) = &self.text else {
            return;
        };
        let Some(mark) = self.doc.find(session.id) else {
            return;
        };
        let glyphs = self.glyphs();
        let (Some(spec), Some(b)) = (text_spec(mark), text_of(mark, self.doc.width as f32, glyphs.as_ref())) else {
            return;
        };
        let caret = text::caret_from(&b, &spec, p, glyphs.as_ref());
        if let Some(session) = &mut self.text {
            session.caret = caret;
            session.anchor = caret;
            session.marked = None;
            session.blink.restart();
        }
        cx.notify();
    }

    /// Replaces `range` (bytes) of the text with `new`, the caret after it.
    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        let Some(session) = &mut self.text else {
            return;
        };
        let Some(Mark { shape: Shape::Text { text, .. }, .. }) = self.doc.find_mut(session.id) else {
            return;
        };
        session.undo.push((text.clone(), session.caret));
        if session.undo.len() > TEXT_UNDO {
            session.undo.remove(0);
        }
        session.redo.clear();
        let range = range.start.min(text.len())..range.end.min(text.len());
        text.replace_range(range.clone(), new);
        session.caret = range.start + new.len();
        session.anchor = session.caret;
        session.blink.restart();
        self.doc.touch();
        self.text_changed(cx);
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        let line = self.caret_line();
        if let Some(session) = &mut self.text
            && session.line != line
        {
            session.line = line;
            self.caret_view(false);
        }
        cx.notify();
    }

    fn caret_line(&self) -> usize {
        match (self.session_text(), &self.text) {
            (Some((_, b)), Some(session)) => text::caret_line(&b, session.caret),
            _ => 0,
        }
    }

    /// The caret's top-left and height in image px.
    pub fn caret_rect(&self) -> Option<(Pt, f32)> {
        let session = self.text.as_ref()?;
        let mark = self.doc.find(session.id)?;
        let glyphs = self.glyphs();
        let spec = text_spec(mark)?;
        let b = text_of(mark, self.doc.width as f32, glyphs.as_ref())?;
        let (at, _) = text::caret_at(&b, &spec, session.caret, glyphs.as_ref());
        Some((at, b.line_height))
    }

    /// Moves the view so the caret's line sits mid-canvas with the text
    /// readable, over the keyboard's motion when `entering`.
    pub fn caret_view(&mut self, entering: bool) {
        let (Some((at, line_height)), Some((_, b))) = (self.caret_rect(), self.session_text()) else {
            return;
        };
        let size = line_height / 1.25;
        let c = self.canvas_rect();
        let v = self.view;
        let s = if entering { self.clamp_scale(v.s.max(MIN_EM / size)) } else { v.s };
        let mut x = v.x + b.x * v.s - b.x * s;
        let box_left = x + b.x * s;
        if box_left < c.x + 24.0 {
            x += c.x + 24.0 - box_left;
        }
        let caret_x = x + at[0] * s;
        if caret_x > c.right() - 24.0 {
            x -= caret_x - (c.right() - 24.0);
        }
        let mut y = c.y + c.h / 2.0 - (at[1] + line_height / 2.0) * s;
        // Without an on-screen keyboard nothing moves unless the caret
        // would leave the canvas.
        if self.keyboard <= 0.0 && s == v.s {
            let top = v.y + at[1] * v.s;
            let bottom = top + line_height * v.s;
            y = if top < c.y + 8.0 {
                v.y + (c.y + 24.0 - top)
            } else if bottom > c.bottom() - 8.0 {
                v.y - (bottom - (c.bottom() - 24.0))
            } else {
                v.y
            };
        }
        let to = View { s, x, y };
        if (to.x - v.x).abs() + (to.y - v.y).abs() + (to.s - v.s).abs() * 100.0 < 0.5 {
            return;
        }
        self.fitted = false;
        let millis = if entering { self.keyboard_motion.as_millis().max(200) as u64 } else { 200 };
        self.animate_view(to, millis);
    }

    pub fn text_undo(&mut self, cx: &mut Context<Self>) {
        self.text_history(true, cx);
    }

    pub fn text_redo(&mut self, cx: &mut Context<Self>) {
        self.text_history(false, cx);
    }

    fn text_history(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(session) = &mut self.text else {
            return;
        };
        let Some(Mark { shape: Shape::Text { text, .. }, .. }) = self.doc.find_mut(session.id) else {
            return;
        };
        let (from, to) = if back { (&mut session.undo, &mut session.redo) } else { (&mut session.redo, &mut session.undo) };
        let Some((old, caret)) = from.pop() else {
            return;
        };
        to.push((std::mem::replace(text, old), session.caret));
        session.caret = caret.min(text.len());
        session.anchor = session.caret;
        self.doc.touch();
        self.text_changed(cx);
    }

    /// A key while typing; true when it was the text's.
    pub fn text_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((text, b)) = self.session_text() else {
            return false;
        };
        let session = self.text.as_ref().expect("a session with a text");
        let (caret, selection) = (session.caret, session.selection());
        let m = &key.modifiers;
        let ctrl = m.control || m.platform;
        let moved = |editor: &mut Editor<H>, to: usize, extend: bool| {
            if let Some(session) = &mut editor.text {
                session.caret = to;
                if !extend {
                    session.anchor = to;
                }
                session.blink.restart();
            }
        };
        match key.key.as_str() {
            "escape" => self.end_text(cx),
            "enter" if ctrl => self.end_text(cx),
            "enter" => self.replace(selection, "\n", cx),
            "backspace" if !selection.is_empty() => self.replace(selection, "", cx),
            "backspace" => self.replace(prev_boundary(&text, caret)..caret, "", cx),
            "delete" if !selection.is_empty() => self.replace(selection, "", cx),
            "delete" => self.replace(caret..next_boundary(&text, caret), "", cx),
            "left" => moved(self, prev_boundary(&text, caret), m.shift),
            "right" => moved(self, next_boundary(&text, caret), m.shift),
            "home" => moved(self, b.lines.get(text::caret_line(&b, caret)).map_or(0, |l| l.start), m.shift),
            "end" => moved(self, b.lines.get(text::caret_line(&b, caret)).map_or(text.len(), |l| l.end), m.shift),
            "up" | "down" => {
                let glyphs = self.glyphs();
                let mark = self.doc.find(self.text.as_ref().map_or(0, |s| s.id)).cloned();
                if let Some(spec) = mark.as_ref().and_then(text_spec) {
                    let (at, _) = text::caret_at(&b, &spec, caret, glyphs.as_ref());
                    let dy = if key.key == "up" { -b.line_height * 0.5 } else { b.line_height * 1.5 };
                    let to = text::caret_from(&b, &spec, [at[0], at[1] + dy], glyphs.as_ref());
                    moved(self, to, m.shift);
                }
            }
            "a" if ctrl => {
                if let Some(session) = &mut self.text {
                    session.anchor = 0;
                    session.caret = text.len();
                }
            }
            "c" | "x" if ctrl => {
                if !selection.is_empty() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text[selection.clone()].to_owned()));
                    if key.key == "x" {
                        self.replace(selection, "", cx);
                    }
                }
            }
            "v" if ctrl => {
                if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(selection, &pasted, cx);
                }
            }
            "z" if ctrl && m.shift => self.text_redo(cx),
            "z" if ctrl => self.text_undo(cx),
            "y" if ctrl => self.text_redo(cx),
            "tab" => {}
            _ => return false,
        }
        let _ = window;
        cx.notify();
        true
    }

    /// Where the editor's input handler sits for the input method: the
    /// text's box on the window.
    pub fn text_bounds(&self) -> Option<Bounds<Pixels>> {
        let (_, b) = self.session_text()?;
        let r = self.view.rect_to_u(&crate::geom::Rect::new(b.x, b.y, b.w, b.h));
        Some(Bounds::new(point(px(r.x), px(r.y)), size(px(r.w.max(1.0)), px(r.h.max(1.0)))))
    }

    pub fn blink_visible(&self, now: Instant) -> bool {
        self.text.as_ref().is_some_and(|session| self.look.reduced_motion() || session.blink.visible(now))
    }
}

impl<H: Host> EntityInputHandler for Editor<H> {
    fn text_for_range(&mut self, range: Range<usize>, adjusted: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let (text, _) = self.session_text()?;
        let (start, end) = (from_utf16(&text, range.start), from_utf16(&text, range.end));
        adjusted.replace(to_utf16(&text, start)..to_utf16(&text, end));
        Some(text[start..end].to_owned())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let (text, _) = self.session_text()?;
        let session = self.text.as_ref()?;
        let selection = session.selection();
        Some(UTF16Selection {
            range: to_utf16(&text, selection.start)..to_utf16(&text, selection.end),
            reversed: session.caret < session.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let (text, _) = self.session_text()?;
        let marked = self.text.as_ref()?.marked.clone()?;
        Some(to_utf16(&text, marked.start)..to_utf16(&text, marked.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(session) = &mut self.text {
            session.marked = None;
        }
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        let Some((text, _)) = self.session_text() else {
            return;
        };
        let session = self.text.as_ref().expect("a session with a text");
        let range = range
            .map(|r| from_utf16(&text, r.start)..from_utf16(&text, r.end))
            .or(session.marked.clone())
            .unwrap_or(session.selection());
        self.replace(range, new, cx);
        if let Some(session) = &mut self.text {
            session.marked = None;
        }
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, selected: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let Some((text, _)) = self.session_text() else {
            return;
        };
        let session = self.text.as_ref().expect("a session with a text");
        let range = range
            .map(|r| from_utf16(&text, r.start)..from_utf16(&text, r.end))
            .or(session.marked.clone())
            .unwrap_or(session.selection());
        let start = range.start;
        self.replace(range, new, cx);
        if let Some(session) = &mut self.text {
            session.marked = (!new.is_empty()).then(|| start..start + new.len());
            if let Some(selected) = selected {
                session.anchor = start + from_utf16(new, selected.start);
                session.caret = start + from_utf16(new, selected.end);
            }
        }
    }

    fn bounds_for_range(&mut self, range: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let (text, b) = self.session_text()?;
        let session = self.text.as_ref()?;
        let mark = self.doc.find(session.id)?;
        let spec = text_spec(mark)?;
        let glyphs = self.glyphs();
        let (at, _) = text::caret_at(&b, &spec, from_utf16(&text, range.start), glyphs.as_ref());
        let [x, y] = self.view.to_u(at);
        let h = b.line_height * self.view.s;
        Some(Bounds::new(point(px(x), px(y)), size(px(2.0), px(h))))
    }

    fn character_index_for_point(&mut self, p: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let (text, b) = self.session_text()?;
        let session = self.text.as_ref()?;
        let mark = self.doc.find(session.id)?;
        let spec = text_spec(mark)?;
        let glyphs = self.glyphs();
        let at = self.view.to_img([f32::from(p.x), f32::from(p.y)]);
        Some(to_utf16(&text, text::caret_from(&b, &spec, at, glyphs.as_ref())))
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.text.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_round_trip() {
        let text = "aé😀b";
        assert_eq!(utf16_len(text), 5);
        assert_eq!(to_utf16(text, text.len()), 5);
        assert_eq!(from_utf16(text, 2), 3);
        assert_eq!(from_utf16(text, 4), 7);
        assert_eq!(prev_boundary(text, 7), 3);
        assert_eq!(next_boundary(text, 3), 7);
    }
}
