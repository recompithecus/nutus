//! Crop's session. Entering shows the whole image with the crop rectangle;
//! another tool, Enter or ✓ keep it; Esc or Back cancel the changes made
//! since entering. One undo step per session.

use denial_look::motion;
use gpui::Context;

use super::host::Host;
use super::editor::{CropSession, Editor};
use super::input::CropGrab;
use crate::crop;
use crate::geom::{Handle, Pt, Rect};
use crate::style::{Aspect, Tool};

impl<H: Host> Editor<H> {
    pub fn enter_crop(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        self.sel = None;
        let full = self.doc.full();
        self.crop = Some(CropSession { rect: self.doc.crop.unwrap_or(full), before: self.doc.crop });
        self.styles.aspect = Aspect::Free;
        self.fitted = true;
        let to = self.fit_for(&full);
        self.animate_view(to, motion::SLIDE);
        self.tool = Tool::Crop;
        cx.notify();
    }

    /// Leaves crop: `keep` applies the rectangle, else it reverts.
    pub fn exit_crop(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(session) = self.crop.take() else {
            return;
        };
        let next = if keep {
            (!crop::is_full(&session.rect, self.img_size())).then_some(session.rect)
        } else {
            session.before
        };
        if keep && next != session.before {
            let mut before = self.doc.snapshot();
            before.crop = session.before;
            self.doc.crop = next;
            self.doc.commit(before);
        } else {
            self.doc.crop = next;
            self.doc.touch();
        }
        if self.tool == Tool::Crop {
            self.tool = Tool::Pen;
        }
        self.fitted = true;
        let to = self.fit();
        self.animate_view(to, motion::SLIDE);
        cx.notify();
    }

    pub fn set_aspect(&mut self, aspect: Aspect, cx: &mut Context<Self>) {
        self.styles.aspect = aspect;
        let img = self.img_size();
        if let (Some(session), Some(ratio)) = (&mut self.crop, crop::ratio(aspect, img)) {
            session.rect = crop::fit_aspect(&session.rect, ratio);
        }
        cx.notify();
    }

    pub fn reset_crop(&mut self, cx: &mut Context<Self>) {
        let full = self.doc.full();
        if let Some(session) = &mut self.crop {
            session.rect = full;
        }
        self.styles.aspect = Aspect::Free;
        cx.notify();
    }

    /// The crop's edge or corner under `p` (u), or the inside to move it.
    pub fn crop_grab_at(&self, p: Pt, hit: f32) -> Option<CropGrab> {
        let session = self.crop.as_ref()?;
        let r = session.rect.norm();
        let nearest = Handle::ALL
            .iter()
            .map(|&handle| {
                let at = self.view.to_u(handle.at(&r));
                // Corners win a tie with the edge ticks beside them.
                let bias = if handle.corner() { 0.0 } else { 0.01 };
                (handle, (at[0] - p[0]).abs().max((at[1] - p[1]).abs()) + bias)
            })
            .filter(|(_, d)| *d <= hit / 2.0 + 0.01)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((handle, _)) = nearest {
            return Some(CropGrab::Edge(handle));
        }
        self.view.rect_to_u(&r).contains(p).then_some(CropGrab::Move)
    }

    pub fn drag_crop(&mut self, grab: CropGrab, r0: Rect, p: Pt, delta: Pt, keep_aspect: bool) {
        let img = self.img_size();
        let min = crop::MIN_SIDE_LP * self.px_per_lp();
        let ratio = if keep_aspect { Some(r0.w / r0.h.max(1.0)) } else { crop::ratio(self.styles.aspect, img) };
        let Some(session) = &mut self.crop else {
            return;
        };
        session.rect = match grab {
            CropGrab::Move => crop::moved(&r0, delta, img),
            CropGrab::Edge(handle) => crop::resized(&r0, handle, p, ratio, min, img),
        };
    }
}
