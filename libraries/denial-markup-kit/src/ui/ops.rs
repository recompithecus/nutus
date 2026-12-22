//! What the chrome and the keys do to marks: tools, styles, selection,
//! delete, undo and redo.

use std::sync::Arc;

use denial_look::motion;
use gpui::Context;

use super::host::Host;
use super::editor::Editor;
use crate::doc::{Mark, RedactMode, Shape};
use crate::raster::NoFont;
use crate::style::{self, Tool};
use crate::text::Glyphs;

/// The selected-tool pill travels to a new tool this long (SNAPPY's settle).
const PILL: u64 = 180;

/// One change to a style, of the tool's next mark or of the selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleChange {
    Color(usize),
    Width(usize),
    Size(usize),
    Filled(bool),
    Label(bool),
    Mode(RedactMode),
    Strength(usize),
}

/// The values the options show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    pub kind: Tool,
    pub color: usize,
    pub width: usize,
    pub size: usize,
    pub filled: bool,
    pub label: bool,
    pub mode: RedactMode,
    pub strength: usize,
    /// The values are a selected mark's.
    pub selection: bool,
    /// When that mark shows, in an app that has time.
    pub shows: Option<super::host::Shows>,
    /// Whether the Redact options offer Find, and its state.
    pub find: FindOpt,
}

/// Find in the Redact options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindOpt {
    /// Not offered: another tool, a selection, crop, or an app without it.
    Off,
    Ready,
    /// A read is under way.
    Reading,
}

pub fn tool_of(mark: &Mark) -> Tool {
    match mark.shape {
        Shape::Pen { .. } => Tool::Pen,
        Shape::Marker { .. } => Tool::Marker,
        Shape::Arrow { .. } => Tool::Arrow,
        Shape::Box { .. } => Tool::Box,
        Shape::Text { .. } => Tool::Text,
        Shape::Redact { .. } => Tool::Redact,
    }
}

fn widths(kind: Tool) -> &'static [f32; 3] {
    match kind {
        Tool::Pen => &style::PEN_WIDTHS,
        Tool::Marker => &style::MARKER_WIDTHS,
        _ => &style::SHAPE_WIDTHS,
    }
}

impl<H: Host> Editor<H> {
    pub fn glyphs(&self) -> Arc<dyn Glyphs + Send + Sync> {
        match &self.font {
            Some(font) => font.clone(),
            None => Arc::new(NoFont),
        }
    }

    fn cap(&self, lp: f32) -> f32 {
        style::cap_width(lp, self.px_per_lp(), (self.doc.width, self.doc.height))
    }

    pub fn add_mark(&mut self, mark: Mark, select: bool, cx: &mut Context<Self>) {
        let before = self.doc.snapshot();
        let id = mark.id;
        self.doc.marks.push(mark);
        self.doc.commit(before);
        if select {
            self.select(Some(id));
        }
        H::changed(self, cx);
        self.sync_layer(cx);
    }

    pub fn select(&mut self, id: Option<u64>) {
        if self.sel == id {
            return;
        }
        self.sel = id;
        if id.is_some() {
            self.appear = Some(self.look.tween(motion::APPEAR));
        }
        self.close_pop();
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        if self.crop.is_some() && tool != Tool::Crop {
            self.exit_crop(true, cx);
        }
        self.close_pop();
        if tool == Tool::Crop && self.crop.is_none() {
            self.enter_crop(cx);
        }
        // The pill travels when both tools are cells of the tool group.
        let inline = |t: Tool| {
            self.plan.group(crate::plan::GroupId::Tools).is_some_and(|g| g.items.iter().any(|p| super::chrome::tool_of_item(p.item) == Some(t)))
        };
        if tool != self.tool && inline(tool) && inline(self.tool) {
            self.pill = Some((self.tool, self.look.tween(PILL)));
        }
        // A name the cell does not show is said once the tool is picked.
        if tool != self.tool && inline(tool) && !self.plan.labels {
            self.show_chip(tool.name(), false);
        }
        self.tool = tool;
        self.sel = None;
        cx.notify();
    }

    pub fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(mark) = self.selected().cloned() else {
            return;
        };
        let before = self.doc.snapshot();
        self.doc.remove(mark.id);
        self.doc.commit(before);
        self.vanish = Some((mark, self.look.tween(motion::VANISH)));
        self.sel = None;
        self.close_pop();
        H::changed(self, cx);
        self.sync_layer(cx);
        cx.notify();
    }

    /// What the options edit: the selected mark, or the tool's next mark.
    pub fn values(&self) -> Values {
        let s = &self.styles;
        let mut v = Values {
            kind: if self.crop.is_some() { Tool::Crop } else { self.tool },
            color: 0,
            width: 1,
            size: s.text.1,
            filled: s.boxes.2,
            label: s.text.2,
            mode: s.redact.0,
            strength: s.redact.1,
            selection: false,
            shows: None,
            find: FindOpt::Off,
        };
        (v.color, v.width) = match v.kind {
            Tool::Pen => s.pen,
            Tool::Marker => s.marker,
            Tool::Arrow => s.arrow,
            Tool::Box => (s.boxes.0, s.boxes.1),
            Tool::Text => (s.text.0, 1),
            _ => (0, 1),
        };
        let mark = self.text.as_ref().and_then(|t| self.doc.find(t.id)).or_else(|| self.selected()).filter(|_| self.crop.is_none());
        let Some(mark) = mark else {
            if H::FIND_PRIVATE && v.kind == Tool::Redact {
                let reading = self.find.as_ref().is_some_and(|f| !f.panel_up());
                v.find = if reading { FindOpt::Reading } else { FindOpt::Ready };
            }
            return v;
        };
        v.kind = tool_of(mark);
        v.selection = true;
        v.shows = H::shows(self);
        v.color = mark.color;
        match &mark.shape {
            Shape::Pen { width, .. } | Shape::Marker { width, .. } | Shape::Arrow { width, .. } | Shape::Box { width, .. } => {
                let table = widths(v.kind);
                v.width = (0..3).min_by(|&a, &b| (self.cap(table[a]) - width).abs().total_cmp(&(self.cap(table[b]) - width).abs())).unwrap_or(1);
                if let Shape::Box { filled, .. } = &mark.shape {
                    v.filled = *filled;
                }
            }
            Shape::Text { size, label, .. } => {
                let lp = self.px_per_lp();
                v.size = (0..3).min_by(|&a, &b| (style::TEXT_SIZES[a] * lp - size).abs().total_cmp(&(style::TEXT_SIZES[b] * lp - size).abs())).unwrap_or(1);
                v.label = *label;
            }
            Shape::Redact { mode, strength, .. } => {
                v.mode = *mode;
                v.strength = *strength;
            }
        }
        v
    }

    /// Changes a style: of the selection (one undo step) or the text being
    /// typed, and of the tool's next mark.
    pub fn set_style(&mut self, change: StyleChange, cx: &mut Context<Self>) {
        let kind = self.values().kind;
        let s = &mut self.styles;
        match (kind, change) {
            (Tool::Pen, StyleChange::Color(c)) => s.pen.0 = c,
            (Tool::Pen, StyleChange::Width(w)) => s.pen.1 = w,
            (Tool::Marker, StyleChange::Color(c)) => s.marker.0 = c,
            (Tool::Marker, StyleChange::Width(w)) => s.marker.1 = w,
            (Tool::Arrow, StyleChange::Color(c)) => s.arrow.0 = c,
            (Tool::Arrow, StyleChange::Width(w)) => s.arrow.1 = w,
            (Tool::Box, StyleChange::Color(c)) => s.boxes.0 = c,
            (Tool::Box, StyleChange::Width(w)) => s.boxes.1 = w,
            (Tool::Box, StyleChange::Filled(f)) => s.boxes.2 = f,
            (Tool::Text, StyleChange::Color(c)) => s.text.0 = c,
            (Tool::Text, StyleChange::Size(z)) => s.text.1 = z,
            (Tool::Text, StyleChange::Label(l)) => s.text.2 = l,
            (Tool::Redact, StyleChange::Mode(m)) => s.redact.0 = m,
            (Tool::Redact, StyleChange::Strength(t)) => s.redact.1 = t,
            _ => {}
        }
        let target = self.text.as_ref().map(|t| t.id).or(self.sel).filter(|_| self.crop.is_none());
        if let Some(id) = target
            && let Some(mut mark) = self.doc.find(id).cloned()
        {
            self.restyle(&mut mark, change);
            if self.text.is_some() {
                // Typing's session takes it as part of its one undo step.
                self.doc.replace(mark);
            } else {
                let before = self.doc.snapshot();
                self.doc.replace(mark);
                self.doc.commit(before);
            }
            self.sync_layer(cx);
        }
        cx.notify();
    }

    fn restyle(&self, mark: &mut Mark, change: StyleChange) {
        let kind = tool_of(mark);
        let lp = self.px_per_lp();
        match (&mut mark.shape, change) {
            (_, StyleChange::Color(c)) if kind.has_colour() => mark.color = c,
            (Shape::Pen { width, .. } | Shape::Marker { width, .. } | Shape::Arrow { width, .. } | Shape::Box { width, .. }, StyleChange::Width(step)) => {
                *width = self.cap(widths(kind)[step.min(2)]);
            }
            (Shape::Box { filled, .. }, StyleChange::Filled(f)) => *filled = f,
            (Shape::Text { size, .. }, StyleChange::Size(step)) => *size = style::TEXT_SIZES[step.min(2)] * lp,
            (Shape::Text { label, .. }, StyleChange::Label(l)) => *label = l,
            (Shape::Redact { mode, .. }, StyleChange::Mode(m)) => *mode = m,
            (Shape::Redact { strength, .. }, StyleChange::Strength(t)) => *strength = t,
            _ => {}
        }
    }

    /// `[` and `]`: the width, size or strength a step down or up.
    pub fn step_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let v = self.values();
        let step = |value: usize| if up { (value + 1).min(2) } else { value.saturating_sub(1) };
        let change = match v.kind {
            Tool::Text => StyleChange::Size(step(v.size)),
            Tool::Redact => StyleChange::Strength(step(v.strength)),
            Tool::Crop => return,
            _ => StyleChange::Width(step(v.width)),
        };
        self.set_style(change, cx);
    }

    /// X: Pixelate ↔ Blur, Outline ↔ Filled, Label ↔ Plain.
    pub fn toggle_variant(&mut self, cx: &mut Context<Self>) {
        let v = self.values();
        let change = match v.kind {
            Tool::Redact => StyleChange::Mode(if v.mode == RedactMode::Blur { RedactMode::Pixelate } else { RedactMode::Blur }),
            Tool::Box => StyleChange::Filled(!v.filled),
            Tool::Text => StyleChange::Label(!v.label),
            _ => return,
        };
        self.set_style(change, cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.text_undo(cx);
            return;
        }
        if self.crop.is_some() {
            self.exit_crop(false, cx);
            return;
        }
        if self.doc.step_back() {
            self.after_history(cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.text_redo(cx);
            return;
        }
        if self.doc.step_forward() {
            self.after_history(cx);
        }
    }

    fn after_history(&mut self, cx: &mut Context<Self>) {
        if self.sel.is_some_and(|id| self.doc.find(id).is_none()) {
            self.sel = None;
        }
        if self.fitted {
            self.view = self.fit();
        }
        H::changed(self, cx);
        self.sync_layer(cx);
        cx.notify();
    }

    pub fn can_undo(&self) -> bool {
        match &self.text {
            Some(session) => session.can_undo(),
            None => self.doc.can_undo() || self.crop.is_some(),
        }
    }

    pub fn can_redo(&self) -> bool {
        match &self.text {
            Some(session) => session.can_redo(),
            None => self.doc.can_redo(),
        }
    }
}

impl<H: Host> Editor<H> {
    /// The marks that show now, and so can be hit: all of a screenshot's;
    /// of a recording, those whose time holds the playhead, and the
    /// selected one.
    pub fn shown_marks(&self) -> Vec<Mark> {
        self.doc.marks.iter().filter(|mark| Some(mark.id) == self.sel || H::shown(self, mark)).cloned().collect()
    }
}
