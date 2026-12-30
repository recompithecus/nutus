//! The document: the marks over the capture and the crop, in image pixels,
//! with undo and redo as snapshots. One step per add, move, resize, style
//! change, delete, crop session or text session; at most 500 steps.

use serde::{Deserialize, Serialize};

use crate::geom::{Pt, Rect};

pub const MAX_UNDO: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RedactMode {
    Pixelate,
    Blur,
}

/// What a mark is, and its geometry in image pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Shape {
    Pen {
        pts: Vec<Pt>,
        width: f32,
        #[serde(default)]
        straight: bool,
    },
    Marker {
        pts: Vec<Pt>,
        width: f32,
        #[serde(default)]
        straight: bool,
    },
    Arrow {
        a: Pt,
        b: Pt,
        width: f32,
    },
    Box {
        rect: Rect,
        width: f32,
        filled: bool,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        label: bool,
        #[serde(default)]
        fixed_w: Option<f32>,
    },
    Redact {
        rect: Rect,
        mode: RedactMode,
        /// 0, 1 or 2: Light, Medium, Strong.
        strength: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub id: u64,
    /// An index into the palette; unused by a redaction.
    pub color: usize,
    #[serde(flatten)]
    pub shape: Shape,
}

impl Mark {
    pub fn is_redact(&self) -> bool {
        matches!(self.shape, Shape::Redact { .. })
    }

    /// Moved by `d` image pixels.
    pub fn moved(&self, d: Pt) -> Mark {
        let shift = |p: &Pt| [p[0] + d[0], p[1] + d[1]];
        let shape = match &self.shape {
            Shape::Pen { pts, width, straight } => Shape::Pen { pts: pts.iter().map(shift).collect(), width: *width, straight: *straight },
            Shape::Marker { pts, width, straight } => {
                Shape::Marker { pts: pts.iter().map(shift).collect(), width: *width, straight: *straight }
            }
            Shape::Arrow { a, b, width } => Shape::Arrow { a: shift(a), b: shift(b), width: *width },
            Shape::Box { rect, width, filled } => {
                Shape::Box { rect: Rect { x: rect.x + d[0], y: rect.y + d[1], ..*rect }, width: *width, filled: *filled }
            }
            Shape::Text { x, y, text, size, label, fixed_w } => Shape::Text {
                x: x + d[0],
                y: y + d[1],
                text: text.clone(),
                size: *size,
                label: *label,
                fixed_w: *fixed_w,
            },
            Shape::Redact { rect, mode, strength } => {
                Shape::Redact { rect: Rect { x: rect.x + d[0], y: rect.y + d[1], ..*rect }, mode: *mode, strength: *strength }
            }
        };
        Mark { shape, ..self.clone() }
    }
}

/// The marks and the crop at one moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub marks: Vec<Mark>,
    pub crop: Option<Rect>,
    /// What the app keeps beside the marks and the crop, as a recording's
    /// trim: undone, redone and drafted with them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub marks: Vec<Mark>,
    /// The crop in image pixels, or none.
    pub crop: Option<Rect>,
    /// The app's own state: see `Snapshot::extra`.
    pub extra: Option<serde_json::Value>,
    pub width: u32,
    pub height: u32,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Grows on every change, so views know to redraw.
    pub version: u64,
    next_id: u64,
}

impl Doc {
    pub fn new(width: u32, height: u32) -> Self {
        Self { marks: Vec::new(), crop: None, extra: None, width, height, undo: Vec::new(), redo: Vec::new(), version: 0, next_id: 1 }
    }

    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { marks: self.marks.clone(), crop: self.crop, extra: self.extra.clone() }
    }

    /// Takes the marks and crop of `snapshot`, as a draft gives them back.
    pub fn restore(&mut self, snapshot: Snapshot) {
        self.next_id = self.next_id.max(snapshot.marks.iter().map(|m| m.id + 1).max().unwrap_or(1));
        self.marks = snapshot.marks;
        self.crop = snapshot.crop;
        self.extra = snapshot.extra;
        self.touch();
    }

    pub fn touch(&mut self) {
        self.version += 1;
    }

    /// Records the state `before` a change as one undo step.
    pub fn commit(&mut self, before: Snapshot) {
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.touch();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn step_back(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.marks = snapshot.marks;
        self.crop = snapshot.crop;
        self.extra = snapshot.extra;
        self.touch();
        true
    }

    pub fn step_forward(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.marks = snapshot.marks;
        self.crop = snapshot.crop;
        self.extra = snapshot.extra;
        self.touch();
        true
    }

    pub fn find(&self, id: u64) -> Option<&Mark> {
        self.marks.iter().find(|mark| mark.id == id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Mark> {
        self.marks.iter_mut().find(|mark| mark.id == id)
    }

    /// Replaces the mark with `mark`'s id.
    pub fn replace(&mut self, mark: Mark) {
        if let Some(slot) = self.find_mut(mark.id) {
            *slot = mark;
            self.touch();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.marks.retain(|mark| mark.id != id);
        self.touch();
    }

    /// Anything to save: a mark or a crop.
    pub fn dirty(&self) -> bool {
        !self.marks.is_empty() || self.crop.is_some()
    }

    pub fn has_redaction(&self) -> bool {
        self.marks.iter().any(Mark::is_redact)
    }

    pub fn full(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width as f32, self.height as f32)
    }

    /// The output's rectangle: the crop, or the whole image.
    pub fn out_rect(&self) -> Rect {
        self.crop.unwrap_or_else(|| self.full())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(doc: &mut Doc) -> Mark {
        let id = doc.new_id();
        Mark { id, color: 0, shape: Shape::Pen { pts: vec![[1.0, 2.0], [3.0, 4.0]], width: 4.0, straight: false } }
    }

    #[test]
    fn undo_and_redo_step_through_commits() {
        let mut doc = Doc::new(100, 100);
        let before = doc.snapshot();
        let a = pen(&mut doc);
        doc.marks.push(a.clone());
        doc.commit(before);
        let before = doc.snapshot();
        doc.crop = Some(Rect::new(10.0, 10.0, 50.0, 50.0));
        doc.commit(before);
        assert!(doc.step_back());
        assert_eq!(doc.crop, None);
        assert_eq!(doc.marks, vec![a.clone()]);
        assert!(doc.step_back());
        assert!(doc.marks.is_empty());
        assert!(!doc.step_back());
        assert!(doc.step_forward() && doc.step_forward());
        assert_eq!(doc.crop, Some(Rect::new(10.0, 10.0, 50.0, 50.0)));
        assert!(!doc.can_redo());
    }

    #[test]
    fn a_new_change_drops_the_redo_steps() {
        let mut doc = Doc::new(10, 10);
        let before = doc.snapshot();
        let a = pen(&mut doc);
        doc.marks.push(a);
        doc.commit(before);
        doc.step_back();
        assert!(doc.can_redo());
        let before = doc.snapshot();
        doc.crop = Some(Rect::new(0.0, 0.0, 5.0, 5.0));
        doc.commit(before);
        assert!(!doc.can_redo());
    }

    #[test]
    fn undo_keeps_at_most_500_steps() {
        let mut doc = Doc::new(10, 10);
        for _ in 0..520 {
            let before = doc.snapshot();
            let mark = pen(&mut doc);
            doc.marks.push(mark);
            doc.commit(before);
        }
        let mut steps = 0;
        while doc.step_back() {
            steps += 1;
        }
        assert_eq!(steps, MAX_UNDO);
        assert_eq!(doc.marks.len(), 20);
    }

    #[test]
    fn a_moved_mark_keeps_its_id_and_style() {
        let mark = Mark { id: 7, color: 3, shape: Shape::Arrow { a: [0.0, 0.0], b: [10.0, 0.0], width: 2.0 } };
        let moved = mark.moved([5.0, -1.0]);
        assert_eq!(moved.id, 7);
        assert_eq!(moved.color, 3);
        assert_eq!(moved.shape, Shape::Arrow { a: [5.0, -1.0], b: [15.0, -1.0], width: 2.0 });
    }

    #[test]
    fn marks_round_trip_through_json() {
        let marks = vec![
            Mark { id: 1, color: 1, shape: Shape::Marker { pts: vec![[0.0, 0.0]], width: 20.0, straight: true } },
            Mark { id: 2, color: 0, shape: Shape::Redact { rect: Rect::new(1.0, 2.0, 3.0, 4.0), mode: RedactMode::Blur, strength: 2 } },
            Mark {
                id: 3,
                color: 4,
                shape: Shape::Text { x: 1.0, y: 2.0, text: "Hi\nthere".into(), size: 48.0, label: true, fixed_w: None },
            },
        ];
        let json = serde_json::to_string(&marks).unwrap();
        let back: Vec<Mark> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, marks);
    }
}
