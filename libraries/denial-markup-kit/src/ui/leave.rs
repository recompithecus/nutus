//! Leaving the editor: ×, Discard and Back, and the app's Copy, Save, Done
//! and Share behind one name each.

use gpui::Context;

use super::editor::Editor;
use super::host::Host;
use super::render::Leave;
use super::sheets::Sheet;
use crate::apps::App;

impl<H: Host> Editor<H> {
    pub fn copy(&mut self, cx: &mut Context<Self>) {
        H::copy(self, cx);
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        H::save(self, cx);
    }

    pub fn done(&mut self, cx: &mut Context<Self>) {
        H::done(self, cx);
    }

    pub fn share_to(&mut self, app: App, cx: &mut Context<Self>) {
        H::share_to(self, app, cx);
    }

    /// ×: with marks it asks first; with none it just closes.
    pub fn close_ask(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        if H::dirty(self) || self.crop.is_some() {
            self.open_sheet(Sheet::Discard, cx);
        } else {
            self.discard(cx);
        }
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = crate::drafts::dir_for(H::STATE) {
            crate::drafts::forget(&dir, &self.path);
        }
        self.leave(Leave::Back, cx);
    }

    /// Back and Esc: the innermost state first, then close with a draft.
    pub fn back(&mut self, cx: &mut Context<Self>) {
        if self.abort_gesture(cx) {
            return;
        }
        if self.text.is_some() {
            self.end_text(cx);
        } else if self.find.is_some() {
            self.cancel_find(cx);
        } else if let Some(kind) = self.sheet.as_ref().filter(|sheet| !sheet.leaving).map(|sheet| sheet.kind) {
            match kind {
                Sheet::App(app) if H::sheet_back(self, app, cx) => {}
                _ => self.close_sheet(cx),
            }
        } else if self.pop.is_some() {
            self.close_pop();
        } else if self.crop.is_some() {
            self.exit_crop(false, cx);
        } else if self.sel.is_some() {
            self.select(None);
        } else {
            if self.ready() {
                self.keep_draft();
            }
            self.leave(Leave::Back, cx);
            return;
        }
        cx.notify();
    }
}
