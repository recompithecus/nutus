//! The check in the Share sheet, the last gate before the picture leaves:
//! the picture with what it would hide, "3 private details" and their
//! kinds, Review in Markup, and the choice Share hidden (chosen) / Share as
//! is over Copy image and the apps. When it could not check: "Not checked
//! for private details", why, and Check now (an interactive read, which may
//! use the CPU). Nothing found, or the switch off: the sheet as before.
//! Its sizes are `crate::auto::sheet_plan`'s.

use std::sync::Arc;

use denial_look::mobile::TOUCH;
use denial_look::{INSET, nested_radius};
use denial_look_gpui::{control_fill, solid};
use denial_privacy::check::Mode;
use denial_privacy::report::{Find, Skip, Status};
use denial_privacy::{pixels, words};
use gpui::{AnyElement, Context, FontWeight, IntoElement, ObjectFit, RenderImage, div, img, prelude::*, px};
use image::Frame;

use super::caution;
use super::editor::Editor;
use super::host::Host;
use super::icons::{Glyph, glyph};
use crate::auto::{self, Origin, SheetPlan};

/// What the sheet's check says now.
pub enum Said {
    /// Nothing to say: no check, nothing found, or the switch is off.
    Quiet,
    Checking,
    Found(Vec<Find>),
    NotChecked(Skip),
}

/// The white edge around a find in the preview, as Find draws it.
const EDGE: f32 = 1.5;

impl<H: Host> Editor<H> {
    /// The sheet opened: the check on open serves if it read the picture;
    /// else a check for Share now.
    pub fn auto_on_share(&mut self, cx: &mut Context<Self>) {
        if !H::FIND_PRIVATE || self.auto.state.checking.is_some() {
            return;
        }
        self.auto.state.share_as_is = false;
        let read = matches!(&self.auto.state.result, Some((_, c)) if matches!(c.status, Status::Found | Status::Nothing));
        if read {
            self.build_share_preview(cx);
        } else {
            self.start_auto_check(Origin::Share, Mode::Automatic, cx);
        }
    }

    pub fn share_said(&self) -> Said {
        if !H::FIND_PRIVATE {
            return Said::Quiet;
        }
        if self.auto.state.checking.is_some() {
            return Said::Checking;
        }
        match &self.auto.state.result {
            Some((_, c)) if c.status == Status::Found => {
                let finds = auto::uncovered(&c.finds, &self.doc.marks);
                if finds.is_empty() { Said::Quiet } else { Said::Found(finds) }
            }
            Some((_, c)) if matches!(c.status, Status::Skipped | Status::Failed) => Said::NotChecked(c.skip.clone().unwrap_or_else(|| Skip::new("unknown", "It could not read"))),
            _ => Said::Quiet,
        }
    }

    /// The sheet's sizes while its check says something.
    pub fn share_plan(&self) -> Option<SheetPlan> {
        if matches!(self.share_said(), Said::Quiet) {
            return None;
        }
        let aspect = self.doc.width as f32 / self.doc.height.max(1) as f32;
        Some(auto::sheet_plan(self.window_size.0, self.window_size.1, aspect))
    }

    /// The next copy or share from the sheet sends the finds hidden.
    pub fn share_hides(&self) -> bool {
        !self.auto.state.share_as_is && matches!(self.share_said(), Said::Found(_))
    }

    /// The finds a share from the sheet hides now: none unless it was asked
    /// through the sheet with Share hidden.
    pub fn egress_finds(&self) -> Vec<Find> {
        match (self.auto.state.egress, self.share_said()) {
            (true, Said::Found(finds)) => finds,
            _ => Vec::new(),
        }
    }

    /// The Redact marks a share from the sheet adds (none when it shares
    /// as is), once: the flag goes with it.
    pub fn take_egress_marks(&mut self) -> Vec<crate::doc::Mark> {
        if !std::mem::take(&mut self.auto.state.egress) {
            return Vec::new();
        }
        let Said::Found(finds) = self.share_said() else {
            return Vec::new();
        };
        let boxes: Vec<_> = finds.iter().flat_map(|f| f.boxes.iter().copied()).collect();
        let (mode, strength) = (crate::doc::RedactMode::Pixelate, pixels::DEFAULT_STRENGTH);
        let mut next = self.doc.marks.iter().map(|m| m.id).max().unwrap_or(0) + 1_000_000;
        auto::marks_for(&boxes, mode, strength, || {
            next += 1;
            next
        })
    }

    /// The preview: the picture with the finds hidden, at about twice its
    /// drawn size, off the main thread.
    pub fn build_share_preview(&mut self, cx: &mut Context<Self>) {
        let finds = match self.share_said() {
            Said::Found(f) => f,
            Said::NotChecked(_) => Vec::new(),
            _ => return,
        };
        let Some(base) = self.base.clone() else {
            return;
        };
        let tall = (self.window_size.1 * auto::PREVIEW_SHARE).clamp(auto::PREVIEW_MIN, auto::PREVIEW_MAX) * 2.0 * self.app_unit;
        let px_per_lp = self.px_per_lp();
        let job = cx.background_spawn(async move {
            let boxes: Vec<_> = finds.iter().flat_map(|f| f.boxes.iter().map(|b| b.tuple())).collect();
            let hidden = pixels::hide_boxes(&base, &boxes, px_per_lp);
            let s = (tall / hidden.height() as f32).min(1.0);
            let small = image::imageops::thumbnail(&hidden, ((hidden.width() as f32 * s) as u32).max(1), ((hidden.height() as f32 * s) as u32).max(1));
            let bgra = image::RgbaImage::from_fn(small.width(), small.height(), |x, y| {
                let [r, g, b, a] = small.get_pixel(x, y).0;
                image::Rgba([b, g, r, a])
            });
            Arc::new(RenderImage::new([Frame::new(bgra)]))
        });
        self.auto.preview_task = Some(cx.spawn(async move |this, cx| {
            let image = job.await;
            let _ = this.update(cx, |editor, cx| {
                if let Some(old) = editor.auto.preview.replace(image) {
                    editor.retired.push(old);
                }
                cx.notify();
            });
        }));
    }

    /// The preview and its boxes' edges.
    fn share_preview(&self, plan: &SheetPlan, finds: &[Find]) -> AnyElement {
        let look = &self.look;
        let s = plan.preview_w / self.doc.width.max(1) as f32;
        let radius = nested_radius(look.group_radius(), INSET);
        let edges = finds.iter().flat_map(|f| f.boxes.iter()).map(|b| {
            div()
                .absolute()
                .left(px(b.x * s - EDGE))
                .top(px(b.y * s - EDGE))
                .w(px(b.w * s + 2.0 * EDGE))
                .h(px(b.h * s + 2.0 * EDGE))
                .border(px(EDGE))
                .border_color(gpui::white())
                .rounded(px(2.))
        });
        div()
            .relative()
            .flex_none()
            .w(px(plan.preview_w))
            .h(px(plan.preview_h))
            .rounded(px(radius))
            .overflow_hidden()
            .border_1()
            .border_color(solid(look.palette.separator))
            .bg(control_fill(look))
            .children(self.auto.preview.clone().map(|p| img(p).size_full().object_fit(ObjectFit::Fill)))
            .children(edges)
            .into_any_element()
    }

    fn quiet_button(&self, id: &'static str, word: &'static str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .h(px(TOUCH))
            .px(px(20.))
            .flex()
            .flex_none()
            .items_center()
            .rounded_full()
            .bg(control_fill(&self.look))
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(word)
    }

    /// The words beside the preview, by what the check said.
    fn share_words(&self, said: &Said, plan: &SheetPlan, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let secondary = solid(look.palette.secondary);
        let words = div().flex().flex_col().gap(px(4.)).min_w_0().flex_1().items_start();
        match said {
            Said::Found(finds) => {
                let kinds: Vec<_> = finds.iter().map(|f| f.kind).collect();
                words
                    .child(div().flex().items_center().gap(px(8.)).text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(caution::text(look)).child(caution::shield(look, 20.0)).child(words::title(finds.len())))
                    .child(div().text_size(px(15.)).text_color(secondary).child(words::kinds_text(&kinds)))
                    .child(self.quiet_button("share-review", if plan.compact { "Review" } else { "Review in Markup" }).mt(px(10.)).on_click(cx.listener(|this, _, _, cx| this.review_auto(cx))))
                    .into_any_element()
            }
            Said::NotChecked(skip) => words
                .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("Not checked for private details"))
                .child(div().text_size(px(15.)).text_color(secondary).child(skip.short()))
                .child(self.quiet_button("share-check-now", "Check now").mt(px(10.)).on_click(cx.listener(|this, _, _, cx| this.start_auto_check(Origin::Share, Mode::Interactive, cx))))
                .into_any_element(),
            Said::Checking => words.child(div().text_size(px(15.)).text_color(secondary).child("Checking for private details")).into_any_element(),
            Said::Quiet => words.into_any_element(),
        }
    }

    /// Share hidden (chosen) and Share as is.
    fn share_segments(&self, plan: &SheetPlan, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let hides = !self.auto.state.share_as_is;
        let segment = |id: &'static str| {
            div().id(id).flex_1().h(px(TOUCH)).flex().items_center().justify_center().gap(px(8.)).rounded_full().text_size(px(15.)).cursor_pointer()
        };
        let hidden = segment("share-hidden")
            .child(glyph(Glyph::EyeOff, 20.0, if hides { caution::ink(look) } else { solid(look.palette.secondary) }))
            .child("Share hidden")
            .on_click(cx.listener(|this, _, _, cx| {
                this.auto.state.share_as_is = false;
                cx.notify();
            }));
        let as_is = segment("share-as-is").child("Share as is").on_click(cx.listener(|this, _, _, cx| {
            this.auto.state.share_as_is = true;
            cx.notify();
        }));
        let (on, off) = if hides { (hidden, as_is) } else { (as_is, hidden) };
        let on = if hides { caution::filled(on, look) } else { on.bg(solid(look.palette.control)).text_color(solid(look.palette.foreground)) }.font_weight(FontWeight::SEMIBOLD);
        let off = off.text_color(solid(look.palette.secondary));
        let (first, second) = if hides { (on, off) } else { (off, on) };
        div()
            .flex()
            .when(plan.seg_stack, |d| d.flex_col())
            .gap(px(4.))
            .p(px(4.))
            .rounded(px(TOUCH / 2.0 + 4.0))
            .bg(control_fill(look))
            .child(first)
            .child(second)
            .into_any_element()
    }

    /// The check's part of the sheet, or none when it has nothing to say.
    pub fn share_check(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let said = self.share_said();
        let plan = self.share_plan()?;
        let finds = match &said {
            Said::Found(f) => f.clone(),
            _ => Vec::new(),
        };
        let words = self.share_words(&said, &plan, cx);
        let preview = self.share_preview(&plan, &finds);
        let top = div().flex().gap(px(auto::PREVIEW_GAP)).when(plan.stacked, |d| d.flex_col()).child(preview).child(words);
        Some(div().flex().flex_col().gap(px(16.)).child(top).children(matches!(said, Said::Found(_)).then(|| self.share_segments(&plan, cx))).into_any_element())
    }

    /// How many app rows the sheet shows before its list scrolls, so the
    /// check, the rows and Cancel fit the window.
    pub fn share_rows_shown(&self, most: f32) -> f32 {
        let Some(plan) = self.share_plan() else {
            return most;
        };
        let row = TOUCH + INSET;
        let mut fixed = 40.0 + 30.0 + row + TOUCH + 14.0 + 2.0 * INSET;
        if !plan.side {
            fixed += plan.preview_h + 16.0 + if plan.seg_stack { 2.0 * TOUCH + 12.0 } else { TOUCH + 8.0 } + 2.0 * INSET;
        }
        ((self.window_size.1 * 0.94 - fixed) / row).clamp(1.5, most)
    }
}
