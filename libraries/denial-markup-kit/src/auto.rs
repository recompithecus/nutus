//! The automatic private-details check in Markup, as a model: what the
//! check on open found and how its chip folds into a count on Redact, what
//! the Share sheet's check says and sends, and a file whose details were
//! hidden earlier ("3 details hidden · Undo"). The editor's side is
//! `ui/auto.rs` and `ui/share_check.rs`; the check itself is
//! `denial_privacy::check`'s, the same code `denial-redact` runs.

use std::time::{Duration, Instant};

use denial_ocr::redact::Kind;
use denial_privacy::check::Checked;
use denial_privacy::report::{BoxPx, Find, Status};
use denial_privacy::settings::Detail;

use crate::doc::{Mark, RedactMode, Shape, Snapshot};
use crate::geom::Rect;

/// The found chip folds into the count on Redact after this long.
pub const FOLD_AFTER: Duration = Duration::from_secs(6);
/// The hidden chip ("3 details hidden · Undo") stays this long.
pub const HIDDEN_FOR: Duration = Duration::from_secs(6);
/// Under this window width the chip says only "3 found" (Markup's own
/// `More` threshold: the readout yields, Review stays).
pub const SHORT_CHIP_BELOW: f32 = 420.0;

/// Where a check came from in Markup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// When Markup opened the image.
    Open,
    /// The Share sheet.
    Share,
}

#[derive(Default)]
pub struct AutoState {
    /// A check under way, and for what.
    pub checking: Option<Origin>,
    /// What the last check said, and where it came from.
    pub result: Option<(Origin, Checked)>,
    /// When the found chip showed; it folds after `FOLD_AFTER`.
    pub chip_since: Option<Instant>,
    /// The chip was dismissed by Review or by its fold.
    pub chip_gone: bool,
    /// A file hidden earlier: how many details, since when the chip shows.
    pub hidden: Option<(usize, Instant)>,
    /// The marks that make the file as it is on disk (a file hidden earlier
    /// opens as its original with Redact marks over it): no changes yet
    /// while the document holds just these.
    pub file_marks: Option<Snapshot>,
    /// The Share sheet's choice: Share as is when false.
    pub share_as_is: bool,
    /// The next copy or share leaves through the sheet: the finds go hidden.
    pub egress: bool,
}

impl AutoState {
    /// The finds of the last check that found something.
    pub fn finds(&self) -> &[Find] {
        match &self.result {
            Some((_, c)) if c.status == Status::Found => &c.finds,
            _ => &[],
        }
    }

    /// The chip shows now: something found on open, not folded or gone.
    pub fn chip_up(&self, now: Instant) -> bool {
        !self.chip_gone && !self.finds().is_empty() && self.chip_since.is_some_and(|t| now.saturating_duration_since(t) < FOLD_AFTER)
    }

    /// The count on the Redact tool: the finds once the chip has folded.
    pub fn badge(&self, now: Instant) -> Option<usize> {
        let n = self.finds().len();
        (n > 0 && self.chip_since.is_some() && !self.chip_up(now)).then_some(n)
    }

    /// The hidden chip shows now.
    pub fn hidden_up(&self, now: Instant) -> Option<usize> {
        self.hidden.filter(|(_, t)| now.saturating_duration_since(*t) < HIDDEN_FOR).map(|(n, _)| n)
    }

    /// The finds were dealt with (hidden in Review): the chip and count go.
    pub fn clear_finds(&mut self) {
        self.result = None;
        self.chip_since = None;
        self.chip_gone = true;
    }
}

/// A box as Markup's rectangle.
pub fn rect_of(b: &BoxPx) -> Rect {
    Rect::new(b.x, b.y, b.w, b.h)
}

/// A finding's rule kind for Find's review, from its switch.
pub fn kind_of(d: Detail) -> Kind {
    match d {
        Detail::Email => Kind::Email,
        Detail::Phone => Kind::Phone,
        Detail::Card => Kind::Card,
        Detail::Iban => Kind::Iban,
        Detail::Ip => Kind::Ip,
        Detail::Key => Kind::Token,
        Detail::Code => Kind::OneTimeCode,
    }
}

/// The finds not already under a Redact mark: a box counts as covered when
/// one mark holds it whole.
pub fn uncovered(finds: &[Find], marks: &[Mark]) -> Vec<Find> {
    let covers = |b: &BoxPx| {
        marks.iter().any(|m| match &m.shape {
            Shape::Redact { rect, .. } => {
                let r = rect.norm();
                r.x <= b.x + 0.5 && r.y <= b.y + 0.5 && r.right() >= b.x + b.w - 0.5 && r.bottom() >= b.y + b.h - 0.5
            }
            _ => false,
        })
    };
    finds.iter().filter(|f| !f.boxes.iter().all(covers)).cloned().collect()
}

/// A Redact mark for every box, ids from `next_id` on.
pub fn marks_for(boxes: &[BoxPx], mode: RedactMode, strength: usize, mut next_id: impl FnMut() -> u64) -> Vec<Mark> {
    boxes
        .iter()
        .map(|b| Mark { id: next_id(), color: 0, shape: Shape::Redact { rect: rect_of(b), mode, strength } })
        .collect()
}

// ── The Share sheet's layout (the mock's `sheetPlan`) ─────────────────────

/// A sheet on a wide screen stops growing here.
pub const SHEET_MAX_W: f32 = 600.0;
/// From here (and under `SIDE_MAX_H` tall) the check sits beside the list.
pub const SHEET_SIDE_MIN_W: f32 = 760.0;
pub const SIDE_MAX_H: f32 = 900.0;
pub const SIDE_SHEET_MAX_W: f32 = 1000.0;
/// The preview's height as a share of the window's, and its bounds.
pub const PREVIEW_SHARE: f32 = 0.27;
pub const PREVIEW_MIN: f32 = 120.0;
pub const PREVIEW_MAX: f32 = 330.0;
/// The words beside the preview never get thinner than this.
pub const PREVIEW_WORDS_MIN: f32 = 170.0;
/// The sheet's side padding and the gap beside the preview.
pub const SHEET_SIDE: f32 = 22.0;
pub const PREVIEW_GAP: f32 = 16.0;
/// Two segments side by side need this much; under it they stack.
pub const SEGMENTS_MIN_W: f32 = 360.0;
/// Under this much room beside the preview, "Review in Markup" says "Review".
pub const WORDS_FULL_MIN: f32 = 230.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetPlan {
    pub sheet_w: f32,
    /// The check beside the list (wide and short), not above it.
    pub side: bool,
    pub preview_w: f32,
    pub preview_h: f32,
    /// The preview above the words (no room beside it).
    pub stacked: bool,
    /// The two segments one above the other.
    pub seg_stack: bool,
    /// Review's short name.
    pub compact: bool,
}

/// The Share sheet with a check in a `w` × `h` window, for a picture of
/// `aspect` (width / height).
pub fn sheet_plan(w: f32, h: f32, aspect: f32) -> SheetPlan {
    let aspect = aspect.max(0.05);
    let side = w >= SHEET_SIDE_MIN_W && h < SIDE_MAX_H;
    let sheet_w = if side { w.min(SIDE_SHEET_MAX_W) } else { w.min(SHEET_MAX_W) };
    let mut preview_h = (h * PREVIEW_SHARE).round().clamp(PREVIEW_MIN, PREVIEW_MAX);
    let mut preview_w = (preview_h * aspect).round();
    let inner = (if side { sheet_w / 2.0 } else { sheet_w }) - 2.0 * SHEET_SIDE;
    // The preview shrinks before the words beside it wrap into a stub.
    let room = inner - PREVIEW_WORDS_MIN - PREVIEW_GAP;
    let mut stacked = false;
    if preview_w > room {
        if room >= 60.0 {
            preview_w = room;
            preview_h = (preview_w / aspect).round();
        } else {
            stacked = true;
            preview_w = inner.min((preview_h * aspect).round());
            preview_h = (preview_w / aspect).round();
        }
    }
    SheetPlan { sheet_w, side, preview_w, preview_h, stacked, seg_stack: inner < SEGMENTS_MIN_W, compact: inner - preview_w - PREVIEW_GAP < WORDS_FULL_MIN }
}

#[cfg(test)]
#[path = "auto_tests.rs"]
mod tests;
