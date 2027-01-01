//! The automatic check in the editor: run it when the picture opens (and
//! for the Share sheet), show "3 private details found · Review" quietly at
//! the canvas's bottom, fold it after 6 s into a count on the Redact tool,
//! and for a file whose details were hidden earlier, "3 details hidden ·
//! Undo". Nothing is drawn on the picture and nothing changes until the
//! user taps. The model is `crate::auto`; the sheet's part is
//! `share_check.rs`; the tone is `caution.rs`'s.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use denial_look_gpui::{Grounded, chip, chip_ground, control, solid};
use denial_ocr::Chain;
use denial_privacy::check::{self, Checked, Mode};
use denial_privacy::conditions::Sysfs;
use denial_privacy::originals::{self, Store};
use denial_privacy::recent::{Entry, Recent};
use denial_privacy::report::Status;
use denial_privacy::settings::{self, Context as Where};
use denial_privacy::{files, words};
use gpui::{AnyElement, Context, FontWeight, IntoElement, RenderImage, Task, div, prelude::*, px};

use super::caution;
use super::editor::Editor;
use super::host::Host;
use super::icons::{Glyph, glyph};
use crate::auto::{self, AutoState, Origin};
use crate::doc::Snapshot;
use crate::find::{Find as Review, FindState};
use crate::plan::{GroupId, Item, Mode as PlanMode};
use crate::style::Tool;

/// The editor's side of the automatic check.
#[derive(Default)]
pub struct AutoUi {
    pub state: AutoState,
    /// This phone (NPU) alone within 1 s, kept so npud keeps its models.
    chain: Option<Arc<Mutex<Chain>>>,
    task: Option<Task<()>>,
    timer: Option<Task<()>>,
    /// The Share sheet's preview: the picture with the finds hidden.
    pub preview: Option<Arc<RenderImage>>,
    pub preview_task: Option<Task<()>>,
}

/// The chip's button: a pill inside the chip.
const CHIP_BUTTON_H: f32 = 36.0;

impl<H: Host> Editor<H> {
    /// Opened: a check of the picture, unless its details were hidden
    /// already (the file came back from a hide).
    pub fn auto_on_open(&mut self, cx: &mut Context<Self>) {
        if !H::FIND_PRIVATE || self.auto.state.hidden.is_some() {
            return;
        }
        #[cfg(debug_assertions)]
        if self.debug_auto_open(cx) {
            return;
        }
        self.start_auto_check(Origin::Open, Mode::Automatic, cx);
    }

    /// Reads the picture off the main thread with the readers `mode` allows.
    pub fn start_auto_check(&mut self, origin: Origin, mode: Mode, cx: &mut Context<Self>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let place = if origin == Origin::Open { Where::Markup } else { Where::Share };
        let chain = match mode {
            Mode::Automatic => self.auto.chain.get_or_insert_with(|| Arc::new(Mutex::new(Chain::new(check::readers(Mode::Automatic))))).clone(),
            Mode::Interactive => self.find_chain(),
        };
        self.auto.state.checking = Some(origin);
        let job = cx.background_spawn(async move {
            let mut chain = chain.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let checked = check::check(&base, place, mode, &settings::load(), &Sysfs::default(), &mut chain);
            if checked.status != Status::Off {
                let skip = checked.skip.clone();
                Recent::note(Entry { at_ms: originals::now_ms(), context: place, status: checked.status, count: checked.finds.len(), read_by: checked.read_by.clone(), ms: checked.read_ms, code: skip.as_ref().map(|s| s.code.clone()), reason: skip.map(|s| s.reason) });
            }
            checked
        });
        self.auto.task = Some(cx.spawn(async move |this, cx| {
            let checked = job.await;
            let _ = this.update(cx, |editor, cx| editor.auto_checked(origin, checked, cx));
        }));
        cx.notify();
    }

    pub fn auto_checked(&mut self, origin: Origin, checked: Checked, cx: &mut Context<Self>) {
        self.auto.state.checking = None;
        let found = checked.status == Status::Found;
        self.auto.state.result = Some((origin, checked));
        if origin == Origin::Open && found {
            self.auto.state.chip_since = Some(Instant::now());
            self.auto.state.chip_gone = false;
            self.auto.timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(auto::FOLD_AFTER).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }));
        }
        if origin == Origin::Share || self.sheet.is_some() {
            self.build_share_preview(cx);
        }
        #[cfg(debug_assertions)]
        self.debug_auto_next(cx);
        cx.notify();
    }

    /// Review: the finds open in Find's review, the boxes as the
    /// redactions they will be; nothing is read again.
    pub fn review_auto(&mut self, cx: &mut Context<Self>) {
        let finds = auto::uncovered(self.auto.state.finds(), &self.doc.marks);
        let by = self.auto.state.result.as_ref().and_then(|(_, c)| c.read_by.clone());
        self.auto.state.chip_gone = true;
        if finds.is_empty() {
            cx.notify();
            return;
        }
        if self.sheet.is_some() {
            self.close_sheet(cx);
        }
        self.set_tool(Tool::Redact, cx);
        let review: Vec<Review> = finds
            .iter()
            .map(|f| Review { kind: auto::kind_of(f.kind), rects: f.boxes.iter().map(auto::rect_of).collect(), on: true })
            .collect();
        self.open_review(FindState::reviewing(review, by), cx);
    }

    /// A file hidden earlier opens as its original under Redact marks, one
    /// per hidden box, so one can be taken off alone.
    pub fn open_hidden(&mut self, kept: &originals::Kept, cx: &mut Context<Self>) {
        let (mode, strength) = (crate::doc::RedactMode::Pixelate, denial_privacy::pixels::DEFAULT_STRENGTH);
        let mut next = self.doc.marks.iter().map(|m| m.id).max().unwrap_or(0);
        let marks = auto::marks_for(&kept.boxes, mode, strength, || {
            next += 1;
            next
        });
        let snapshot = Snapshot { marks, crop: None, extra: None };
        self.doc.restore(snapshot.clone());
        self.auto.state.file_marks = Some(snapshot);
        self.auto.state.hidden = Some((kept.count, Instant::now()));
        self.auto.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(auto::HIDDEN_FOR).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        self.sync_layer(cx);
    }

    /// Undo on "3 details hidden": the kept original goes back over the
    /// file, and the marks come off.
    pub fn undo_hidden(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let job = cx.background_spawn(async move { files::restore_file(&path, Where::Markup, Store::user().as_ref()) });
        self.auto.state.hidden = None;
        self.auto.task = Some(cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |editor, cx| {
                match result {
                    Ok(r) if r.status == Status::Restored => {
                        editor.doc.restore(Snapshot::default());
                        editor.auto.state.file_marks = Some(Snapshot::default());
                        editor.sync_layer(cx);
                        editor.show_chip(format!("{} shown again", r.count), false);
                    }
                    Ok(_) => editor.show_chip("The original is no longer kept", true),
                    Err(e) => editor.show_chip(format!("Could not undo. {e}"), true),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Anything to save or keep: the document differs from the file.
    pub fn changed_from_file(&self) -> bool {
        match &self.auto.state.file_marks {
            Some(marks) => self.doc.snapshot() != *marks,
            None => self.doc.dirty(),
        }
    }

    fn chip_button(&self, id: &'static str, word: &'static str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .h(px(CHIP_BUTTON_H))
            .px(px(16.))
            .flex()
            .items_center()
            .rounded_full()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(word)
    }

    /// The found chip or the hidden chip, centred where the notice chip goes.
    pub fn auto_chips(&self, now: Instant, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !H::FIND_PRIVATE || self.find.is_some() || self.sheet.is_some() || self.crop.is_some() || self.text.is_some() {
            return Vec::new();
        }
        let look = &self.look;
        let base = || chip(look).pl(px(14.)).pr(px(5.)).py(px(5.)).gap(px(10.)).text_size(px(15.));
        let element = if let Some(n) = self.auto.state.hidden_up(now) {
            base()
                .child(glyph(Glyph::EyeOff, 20.0, chip_ground(look).ink()))
                .child(words::hidden(n))
                .child(self.chip_button("auto-undo", "Undo").grounded(control(look)).on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.undo_hidden(cx);
                })))
        } else if self.auto.state.chip_up(now) {
            let n = self.auto.state.finds().len();
            let short = self.window_size.0 < auto::SHORT_CHIP_BELOW;
            base()
                .when(!short, |c| c.child(caution::shield(chip_ground(look).mark(caution::fill(look)), 20.0)))
                .child(if short { format!("{n} found") } else { words::found(n) })
                .child(caution::filled(self.chip_button("auto-review", "Review"), look).on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.review_auto(cx);
                })))
        } else {
            return Vec::new();
        };
        let canvas = self.canvas_rect();
        let above = if self.plan.mode == PlanMode::Bars {
            let lowest = self.plan.groups.iter().filter(|g| g.id != GroupId::Top).map(|g| g.rect.y + self.status_top).fold(canvas.bottom(), f32::min);
            self.window_size.1 - lowest + 12.0
        } else {
            self.window_size.1 - canvas.bottom() + 16.0
        };
        vec![div().absolute().left(px(canvas.x)).w(px(canvas.w)).bottom(px(above)).flex().justify_center().child(element).into_any_element()]
    }

    /// The count on the Redact tool (or on what holds it) once the chip has
    /// folded, while the finds are not dealt with.
    pub fn auto_badge(&self, now: Instant) -> Option<AnyElement> {
        if !H::FIND_PRIVATE || self.find.is_some() {
            return None;
        }
        let n = self.auto.state.badge(now)?;
        let r = [Item::Redact, Item::MoreTools, Item::Tool].into_iter().find_map(|i| self.item_rect(i))?;
        let look = &self.look;
        let size = 20.0;
        Some(
            div()
                .absolute()
                .left(px(r.x + r.w / 2.0 + 6.0))
                .top(px(r.y + r.h / 2.0 - 26.0))
                .size(px(size))
                .rounded_full()
                .bg(solid(look.palette.foreground))
                .text_color(solid(look.palette.canvas))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(if n > 99 { "99+".to_string() } else { n.to_string() })
                .into_any_element(),
        )
    }
}


/// Debug builds: `MARKUP_AUTO` drives the check for stills, where there is
/// no npud: `found` reads on open with the CPU (the chip), `later` then
/// folds it (the count), `share` then opens Share, `review` opens the
/// finds in Find's review, `share-failed` opens
/// Share as if the NPU was busy.
#[cfg(debug_assertions)]
impl<H: Host> Editor<H> {
    fn debug_auto_open(&mut self, cx: &mut Context<Self>) -> bool {
        let step = std::env::var("MARKUP_AUTO").unwrap_or_default();
        match step.as_str() {
            "found" | "later" | "share" | "review" => {
                self.start_auto_check(Origin::Open, Mode::Interactive, cx);
                true
            }
            "share-failed" => {
                let skip = denial_privacy::report::Skip::new("npu-busy", "This phone (NPU) was busy: a game was using it");
                let checked = Checked { status: Status::Skipped, finds: Vec::new(), route: None, read_by: None, read_ms: None, skip: Some(skip) };
                self.open_sheet(super::sheets::Sheet::Share, cx);
                // The sheet's own check (no npud here) gives way to the scripted one.
                self.auto.task = None;
                self.auto.state.checking = None;
                self.auto.state.result = Some((Origin::Share, checked));
                self.build_share_preview(cx);
                true
            }
            _ => false,
        }
    }

    /// After the read: `later` folds the chip, `share` opens the sheet.
    pub fn debug_auto_next(&mut self, cx: &mut Context<Self>) {
        match std::env::var("MARKUP_AUTO").unwrap_or_default().as_str() {
            "later" => self.auto.state.chip_since = Some(Instant::now() - auto::FOLD_AFTER),
            "share" => self.open_sheet(super::sheets::Sheet::Share, cx),
            "review" => self.review_auto(cx),
            _ => {}
        }
    }
}
