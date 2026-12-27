//! What a clip's edit holds beside the marks and the crop: the trim, the
//! sound switch, and for each timed mark the span it shows for. It rides
//! in the document's `extra`, so undo, redo and drafts cover it.
//!
//! Times are seconds from the recording's start.

use std::collections::BTreeMap;

use denial_markup_kit::doc::{Doc, Mark, Shape};
use serde::{Deserialize, Serialize};

/// A mark ramps in and out over this long in the saved file.
pub const RAMP: f64 = 0.1;
/// The clip keeps at least this length.
pub const MIN_CLIP: f64 = 0.5;
/// A handle let go this near a clip end means "to that end".
pub const END_SNAP: f64 = 0.12;

/// A start and an end.
pub type Span = [f64; 2];

fn sound_on() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    /// What is kept; none keeps the whole recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<Span>,
    /// The saved file keeps the sound track.
    #[serde(default = "sound_on")]
    pub sound: bool,
    /// When each timed mark shows, by its id. A mark with no span shows
    /// for the whole clip.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spans: BTreeMap<u64, Span>,
}

impl Default for Extra {
    fn default() -> Self {
        Self { trim: None, sound: true, spans: BTreeMap::new() }
    }
}

impl Extra {
    /// The document's, or the default when it holds none.
    pub fn of(doc: &Doc) -> Self {
        doc.extra.as_ref().and_then(|value| serde_json::from_value(value.clone()).ok()).unwrap_or_default()
    }

    /// Puts it in the document, without spans of marks that are gone.
    pub fn put(mut self, doc: &mut Doc) {
        self.spans.retain(|id, _| doc.marks.iter().any(|mark| mark.id == *id));
        doc.extra = if self == Self::default() { None } else { serde_json::to_value(&self).ok() };
        doc.touch();
    }

    /// Anything to save: a trim or the sound dropped.
    pub fn dirty(&self) -> bool {
        self.trim.is_some() || !self.sound
    }

    /// The kept span of a recording `length` long.
    pub fn kept(&self, length: f64) -> Span {
        self.trim.map_or([0.0, length], |[a, b]| [a.clamp(0.0, length), b.clamp(0.0, length)])
    }

    pub fn span(&self, id: u64) -> Option<Span> {
        self.spans.get(&id).copied()
    }
}

/// Does a mark with `span` show at `t`? Its end is not part of it.
pub fn shows_at(span: Option<Span>, t: f64) -> bool {
    span.is_none_or(|[a, b]| t >= a && t < b)
}

/// A redaction and a filled box cut hard: no frame of their span is partly
/// covered.
pub fn cuts_hard(mark: &Mark) -> bool {
    matches!(mark.shape, Shape::Redact { .. } | Shape::Box { filled: true, .. })
}

/// How strongly a mark shows at `t` in the playing or saved clip: 0 outside
/// its span, a 0.1 s ramp at each end, 1 between. Cut hard for a redaction
/// and a filled box. A ramp never reaches past the middle of a short span.
pub fn alpha_at(mark: &Mark, span: Option<Span>, t: f64) -> f32 {
    let Some([a, b]) = span else {
        return 1.0;
    };
    if t < a || t >= b {
        return 0.0;
    }
    if cuts_hard(mark) {
        return 1.0;
    }
    let ramp = RAMP.min((b - a) / 2.0).max(1e-9);
    (((t - a) / ramp).min((b - t) / ramp)).clamp(0.0, 1.0) as f32
}

/// A span from a handle let go at `[a, b]` in a clip kept over `kept`: an
/// edge within `END_SNAP` of a clip end goes to that end, and a span over
/// the whole kept clip is no span.
pub fn settle(span: Span, kept: Span) -> Option<Span> {
    let a = if (span[0] - kept[0]).abs() <= END_SNAP { kept[0] } else { span[0] };
    let b = if (span[1] - kept[1]).abs() <= END_SNAP { kept[1] } else { span[1] };
    (a > kept[0] || b < kept[1]).then_some([a, b])
}

#[cfg(test)]
mod tests {
    use super::*;
    use denial_markup_kit::doc::RedactMode;
    use denial_markup_kit::geom::Rect;

    fn arrow(id: u64) -> Mark {
        Mark { id, color: 0, shape: Shape::Arrow { a: [0.0, 0.0], b: [10.0, 0.0], width: 4.0 } }
    }

    fn redact(id: u64) -> Mark {
        Mark { id, color: 0, shape: Shape::Redact { rect: Rect::new(0.0, 0.0, 9.0, 9.0), mode: RedactMode::Pixelate, strength: 1 } }
    }

    #[test]
    fn a_mark_with_no_span_shows_for_the_whole_clip() {
        assert!(shows_at(None, 0.0) && shows_at(None, 1e6));
        assert_eq!(alpha_at(&arrow(1), None, 3.0), 1.0);
    }

    #[test]
    fn a_span_holds_its_start_and_not_its_end() {
        let span = Some([3.0, 6.0]);
        assert!(!shows_at(span, 2.999) && shows_at(span, 3.0) && shows_at(span, 5.999) && !shows_at(span, 6.0));
    }

    #[test]
    fn a_timed_mark_ramps_over_a_tenth_of_a_second_and_a_redaction_cuts() {
        let span = Some([3.0, 6.0]);
        assert_eq!(alpha_at(&arrow(1), span, 2.99), 0.0);
        assert!((alpha_at(&arrow(1), span, 3.05) - 0.5).abs() < 1e-6);
        assert_eq!(alpha_at(&arrow(1), span, 4.0), 1.0);
        assert!((alpha_at(&arrow(1), span, 5.95) - 0.5).abs() < 1e-6);
        assert_eq!(alpha_at(&arrow(1), span, 6.0), 0.0);
        assert_eq!(alpha_at(&redact(2), span, 3.0), 1.0);
        assert_eq!(alpha_at(&redact(2), span, 5.999), 1.0);
        assert_eq!(alpha_at(&redact(2), span, 6.0), 0.0);
        let filled = Mark { id: 3, color: 0, shape: Shape::Box { rect: Rect::new(0.0, 0.0, 9.0, 9.0), width: 2.0, filled: true } };
        assert_eq!(alpha_at(&filled, span, 3.0), 1.0);
    }

    #[test]
    fn the_extra_rides_in_the_document_and_undo_brings_it_back() {
        let mut doc = Doc::new(10, 10);
        assert_eq!(Extra::of(&doc), Extra::default());
        let before = doc.snapshot();
        let id = doc.new_id();
        doc.marks.push(arrow(id));
        let mut extra = Extra::of(&doc);
        extra.trim = Some([1.0, 4.0]);
        extra.sound = false;
        extra.spans.insert(id, [2.0, 3.0]);
        extra.spans.insert(99, [0.0, 1.0]);
        extra.put(&mut doc);
        doc.commit(before);
        let kept = Extra::of(&doc);
        assert_eq!((kept.trim, kept.sound, kept.span(id), kept.span(99)), (Some([1.0, 4.0]), false, Some([2.0, 3.0]), None));
        assert!(doc.step_back());
        assert_eq!(Extra::of(&doc), Extra::default());
        assert!(doc.step_forward());
        assert_eq!(Extra::of(&doc).trim, Some([1.0, 4.0]));
    }

    #[test]
    fn a_default_extra_leaves_the_document_as_markup_writes_it() {
        let mut doc = Doc::new(10, 10);
        Extra::default().put(&mut doc);
        assert_eq!(doc.extra, None);
        assert!(!serde_json::to_string(&doc.snapshot()).unwrap().contains("extra"));
    }

    #[test]
    fn a_handle_let_go_near_a_clip_end_means_that_end() {
        let kept = [1.0, 9.0];
        assert_eq!(settle([1.1, 5.0], kept), Some([1.0, 5.0]));
        assert_eq!(settle([3.0, 8.9], kept), Some([3.0, 9.0]));
        assert_eq!(settle([1.05, 8.95], kept), None);
        assert_eq!(settle([1.2, 8.8], kept), Some([1.2, 8.8]));
    }
}
