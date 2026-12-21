//! Auto-redact ("Find private info") as a model: what a read found, which
//! finds stay hidden, the words the panel says, where the panel goes, and
//! the Redact marks it adds as one undo step. The editor's side is
//! `ui/find.rs`; reading is `denial_ocr`'s.

use denial_ocr::chain::{Event, Read};
use denial_ocr::redact::{self, Kind};
use denial_ocr::{AllFailed, EngineError};

use crate::doc::{Doc, Mark, RedactMode, Shape};
use crate::geom::{Pt, Rect};
use crate::plan::{GroupId, Mode, Plan};

/// Where a find session stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// The image is being read; `by` is the first reader's name.
    Reading { by: String },
    /// Finds are on the image to review.
    Review,
    /// Every allowed reader failed.
    Failed,
    /// Read, and nothing to hide.
    Nothing,
}

/// One thing found: its boxes in image pixels, and whether it is hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub kind: Kind,
    pub rects: Vec<Rect>,
    pub on: bool,
}

/// What came back from the chain, with the routes' display names.
pub struct Outcome {
    pub result: Result<Read, AllFailed>,
    pub events: Vec<Event>,
    /// (route, display name) of every entry, in order.
    pub names: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FindState {
    pub phase: Phase,
    pub finds: Vec<Find>,
    /// The display name of the reader that served.
    pub served_by: Option<String>,
    /// Why the chain fell back, said only when it did ("the NPU was busy").
    pub fallback: Option<String>,
    /// Display names of the readers tried, when all failed.
    pub tried: Vec<String>,
}

impl FindState {
    pub fn reading(by: &str) -> Self {
        Self { phase: Phase::Reading { by: by.into() }, finds: Vec::new(), served_by: None, fallback: None, tried: Vec::new() }
    }

    /// Finds already in hand (the automatic check's), straight to review.
    pub fn reviewing(finds: Vec<Find>, served_by: Option<String>) -> Self {
        let phase = if finds.is_empty() { Phase::Nothing } else { Phase::Review };
        Self { phase, finds, served_by, fallback: None, tried: Vec::new() }
    }

    /// The state a finished read leaves.
    pub fn from_outcome(o: &Outcome, img_w: u32, img_h: u32) -> Self {
        let name = |route: &str| o.names.iter().find(|(r, _)| r == route).map_or(route.to_string(), |(_, d)| d.clone());
        let fallback = o.events.iter().find_map(|e| match e {
            Event::Failover { from, error, .. } => Some(format!("{} {}", short(&name(from)), why(error))),
            _ => None,
        });
        match &o.result {
            Ok(read) => {
                let finds: Vec<Find> = redact::find(&read.page.lines)
                    .iter()
                    .map(|hit| Find {
                        kind: hit.kind,
                        rects: redact::boxes(hit, img_w, img_h).iter().map(|r| Rect::new(r.x, r.y, r.w, r.h)).collect(),
                        on: true,
                    })
                    .filter(|f| !f.rects.is_empty())
                    .collect();
                let phase = if finds.is_empty() { Phase::Nothing } else { Phase::Review };
                Self { phase, finds, served_by: Some(read.served_by_display.clone()), fallback, tried: Vec::new() }
            }
            Err(failed) => Self {
                phase: Phase::Failed,
                finds: Vec::new(),
                served_by: None,
                fallback: None,
                tried: failed.tried().iter().map(|r| name(r)).collect(),
            },
        }
    }

    /// The panel is up: review, failure or nothing found.
    pub fn panel_up(&self) -> bool {
        !matches!(self.phase, Phase::Reading { .. })
    }

    /// Finds still to hide.
    pub fn hidden(&self) -> usize {
        self.finds.iter().filter(|f| f.on).count()
    }

    /// The panel's title and body.
    pub fn words(&self) -> (String, String) {
        let by = self.served_by.clone().unwrap_or_default();
        match self.phase {
            Phase::Reading { ref by } => (format!("Reading text with {by}"), String::new()),
            Phase::Review => {
                let read = match &self.fallback {
                    Some(why) => format!("Read by {by}: {why}."),
                    None => format!("Read by {by}."),
                };
                (format!("{} found", self.finds.len()), format!("{read} Tap a box to keep it."))
            }
            Phase::Nothing => ("Nothing found".into(), format!("Read by {by}. Names and addresses aren't checked.")),
            Phase::Failed => {
                let body = if self.tried.is_empty() {
                    "No reader is allowed for this. Draw over what to hide.".to_string()
                } else {
                    format!("Tried {}. Draw over what to hide.", list(&self.tried))
                };
                ("Couldn't read the text".into(), body)
            }
        }
    }

    /// Keeps or hides the find under `p` (image px), with `tol` image px of
    /// slack around small boxes. False when nothing is there.
    pub fn toggle_at(&mut self, p: Pt, tol: f32) -> bool {
        for f in &mut self.finds {
            let hit = f.rects.iter().any(|r| {
                let gx = ((tol - r.w) / 2.0).max(0.0);
                let gy = ((tol - r.h) / 2.0).max(0.0);
                p[0] >= r.x - gx && p[0] <= r.right() + gx && p[1] >= r.y - gy && p[1] <= r.bottom() + gy
            });
            if hit {
                f.on = !f.on;
                return true;
            }
        }
        false
    }

    /// Adds a Redact mark per box of every hidden find, as one undo step.
    /// Returns how many finds it hid.
    pub fn apply(&self, doc: &mut Doc, mode: RedactMode, strength: usize) -> usize {
        let hidden: Vec<&Find> = self.finds.iter().filter(|f| f.on).collect();
        if hidden.is_empty() {
            return 0;
        }
        let before = doc.snapshot();
        for f in &hidden {
            for r in &f.rects {
                let id = doc.new_id();
                doc.marks.push(Mark { id, color: 0, shape: Shape::Redact { rect: *r, mode, strength } });
            }
        }
        doc.commit(before);
        hidden.len()
    }
}

/// "This phone (NPU)" -> "the NPU"; other names as they are.
fn short(display: &str) -> String {
    display.strip_prefix("This phone (").and_then(|s| s.strip_suffix(')')).map_or(display.to_string(), |inner| format!("the {inner}"))
}

fn why(e: &EngineError) -> &'static str {
    match e {
        EngineError::Timeout(_) => "was busy",
        EngineError::Unreachable(_) => "is not answering",
        EngineError::NoModel(_) => "has no model for this",
        EngineError::Auth(_) => "refused the key",
        EngineError::RateLimited(_) => "asked to slow down",
        EngineError::ServerError(_) | EngineError::Failed(_) => "failed",
    }
}

/// "a", "a and b", "a, b and c".
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// How the panel lays out in the space it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelShape {
    /// One short bar: words and buttons side by side.
    Strip,
    /// Wider than tall: words above, buttons at the bottom right.
    Bar,
    /// Taller than wide: words above, buttons stacked at the bottom.
    Rail,
}

/// A space shorter than this lays the panel out as a strip.
pub const STRIP_BELOW: f32 = 100.0;
/// The panel's text: title and body sizes and lines, u.
pub const TITLE_TEXT: f32 = 15.0;
pub const TITLE_LINE: f32 = 20.0;
pub const BODY_TEXT: f32 = 13.0;
pub const BODY_LINE: f32 = 17.0;
/// Inside the panel: around and between its parts.
pub const PAD_X: f32 = 12.0;
pub const PAD_Y: f32 = 10.0;
pub const GAP: f32 = 8.0;
/// The narrowest bar panel: Cancel and "Redact 99" side by side.
pub const BAR_MIN_W: f32 = 260.0;
/// A bar panel that has to grow sideways out of narrow rails takes this.
pub const BAR_GROWN_W: f32 = 320.0;
/// An average glyph of the body face, as a share of its size: the panel
/// guesses its lines from it (a guess until measured on the phone).
const GLYPH_W: f32 = 0.52;
/// A rail panel's title wraps to about this many lines.
const RAIL_TITLE_LINES: f32 = 3.0;

/// Where the panel goes and what it takes from the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelLayout {
    pub shape: PanelShape,
    /// The panel, plan u.
    pub rect: Rect,
    /// What the canvas gives up at its bottom (bars) or on the panel's side
    /// (rails), so the image fits beside the panel.
    pub cut: f32,
    /// The panel lies left of the canvas.
    pub left: bool,
    /// The panel lies under the canvas (bars): it cuts the canvas's bottom.
    pub below: bool,
}

impl PanelLayout {
    /// The canvas left beside the panel.
    pub fn canvas(&self, c: Rect) -> Rect {
        match (self.below, self.left) {
            (true, _) => Rect::new(c.x, c.y, c.w, (c.h - self.cut).max(1.0)),
            (_, true) => Rect::new(c.x + self.cut, c.y, (c.w - self.cut).max(1.0), c.h),
            (_, false) => Rect::new(c.x, c.y, (c.w - self.cut).max(1.0), c.h),
        }
    }
}

/// The space the panel starts from, plan u: every group but the top bar
/// and the actions rail, or the one bar there is.
pub fn panel_space(plan: &Plan) -> Option<Rect> {
    let take: Vec<Rect> = plan.groups.iter().filter(|g| !matches!(g.id, GroupId::Top | GroupId::Actions)).map(|g| g.rect).collect();
    let take = if take.is_empty() { plan.groups.iter().map(|g| g.rect).collect() } else { take };
    let first = *take.first()?;
    Some(take.iter().skip(1).fold(first, |a, r| {
        let (x, y) = (a.x.min(r.x), a.y.min(r.y));
        Rect::new(x, y, a.right().max(r.right()) - x, a.bottom().max(r.bottom()) - y)
    }))
}

fn body_lines(body: &str, width: f32) -> f32 {
    let per_line = ((width - 2.0 * PAD_X) / (BODY_TEXT * GLYPH_W)).floor().max(1.0);
    (body.chars().count() as f32 / per_line).ceil().max(1.0)
}

/// The height a bar panel needs for `body` at `width` u.
pub fn bar_height(body: &str, width: f32, btn: f32) -> f32 {
    2.0 * PAD_Y + TITLE_LINE + 3.0 + body_lines(body, width) * BODY_LINE + GAP + btn
}

/// The height a rail panel needs: a wrapped title, the body, two stacked
/// buttons.
fn rail_height(body: &str, width: f32, btn: f32) -> f32 {
    2.0 * PAD_Y + RAIL_TITLE_LINES * TITLE_LINE + 3.0 + body_lines(body, width) * BODY_LINE + 2.0 * GAP + 2.0 * btn
}

/// Lays the panel out for `body`. In bars it takes the bottom groups and
/// grows up over the canvas when its words need it; in rails it takes the
/// tool rails, as a rail when they are tall enough, else as a bar that grows
/// toward the canvas.
pub fn panel_layout(plan: &Plan, body: &str, btn: f32) -> Option<PanelLayout> {
    let space = panel_space(plan)?;
    let left = space.x < plan.canvas.x;
    if space.h < STRIP_BELOW && space.w >= BAR_MIN_W {
        return Some(PanelLayout { shape: PanelShape::Strip, rect: space, cut: 0.0, left, below: plan.mode == Mode::Bars });
    }
    if space.w >= space.h || plan.mode == Mode::Bars {
        let w = space.w.max(BAR_MIN_W);
        let h = bar_height(body, w, btn);
        if plan.mode == Mode::Bars {
            let grow = (h - space.h).max(0.0);
            let rect = Rect::new(space.x, space.y - grow, space.w, space.h + grow);
            return Some(PanelLayout { shape: PanelShape::Bar, rect, cut: grow, left, below: true });
        }
        if w == space.w && h <= space.h {
            return Some(PanelLayout { shape: PanelShape::Bar, rect: space, cut: 0.0, left, below: plan.mode == Mode::Bars });
        }
    }
    if space.h >= rail_height(body, space.w, btn) && space.w < space.h {
        return Some(PanelLayout { shape: PanelShape::Rail, rect: space, cut: 0.0, left, below: plan.mode == Mode::Bars });
    }
    // Rails too small for either: a bar that grows out toward the canvas.
    let w = BAR_GROWN_W.max(space.w);
    let grow = w - space.w;
    let x = if left { space.x } else { space.right() - w };
    Some(PanelLayout { shape: PanelShape::Bar, rect: Rect::new(x, space.y, w, space.h), cut: grow, left, below: false })
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
