//! The end states: Copy, Save, Done, Share, Discard and Back. The image is
//! drawn at its own pixel size off the main thread; a failed save keeps
//! the window open with a chip and shakes ✓.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{AppContext, Context};
use image::RgbaImage;

use super::editor::Editor;
use super::render::Leave;
use super::sheets::Sheet;
use crate::apps::App;
use crate::raster;
use crate::save;

/// What a finished output job brings back.
struct Outcome {
    saved: Option<Result<PathBuf, String>>,
    copied: Option<Result<(), String>>,
    existed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Ctrl+S: stay open.
    Stay,
    /// ✓: close once saved.
    Close,
    /// Copy: the clipboard only.
    Copy,
}

impl Editor {
    /// The image as it will be saved: the crop, redactions in its pixels,
    /// the marks, at the image's own size.
    fn flatten_job(&self) -> Option<impl FnOnce() -> RgbaImage + Send + 'static> {
        let layer = self.layer.as_ref()?;
        let canvas = layer.canvas().clone();
        let marks = self.doc.marks.clone();
        let out = self.doc.out_rect().pixels(self.doc.width, self.doc.height)?;
        Some(move || raster::to_rgba(&raster::render(&canvas, &marks, out)))
    }

    /// The file this session saves to: chosen once, then kept.
    fn target(&mut self) -> PathBuf {
        if let Some(path) = &self.saved_to {
            return path.clone();
        }
        let path = save::target(&self.path, self.args.fresh, |candidate| candidate.exists());
        self.saved_to = Some(path.clone());
        path
    }

    fn run(&mut self, then: Then, cx: &mut Context<Self>) {
        if self.busy || !self.ready() {
            return;
        }
        let Some(flatten) = self.flatten_job() else {
            return;
        };
        let path = (then != Then::Copy).then(|| self.target());
        let clipboard = Arc::clone(&self.clipboard);
        let copy = then != Then::Stay;
        self.busy = true;
        let job = cx.background_spawn(async move {
            let image = flatten();
            let existed = path.as_ref().is_some_and(|path| path.exists());
            let saved = path.map(|path| save::write_png(&path, &image).map(|()| path).map_err(|error| save::reason(&error)));
            let failed = matches!(saved, Some(Err(_)));
            let copied = (copy && !failed).then(|| save::png_bytes(&image).and_then(|png| clipboard.copy_png(&png)));
            Outcome { saved, copied, existed }
        });
        self.work = Some(cx.spawn(async move |this, cx| {
            let outcome = job.await;
            let _ = this.update(cx, |editor, cx| editor.finished(then, outcome, cx));
        }));
        cx.notify();
    }

    fn finished(&mut self, then: Then, outcome: Outcome, cx: &mut Context<Self>) {
        self.busy = false;
        match outcome.saved {
            Some(Err(reason)) => {
                self.saved_to = None;
                self.show_chip(format!("Could not save. {reason}"), true);
                self.shake.start(&self.look);
                cx.notify();
                return;
            }
            Some(Ok(path)) => {
                if let Some(dir) = crate::drafts::dir() {
                    crate::drafts::forget(&dir, &self.path);
                }
                if then == Then::Close {
                    if let Some(Err(error)) = &outcome.copied {
                        eprintln!("denial-markup: copy failed: {error}");
                    }
                    save::print_report(Some(&path), self.doc.has_redaction());
                    self.leave(Leave::Done, cx);
                    return;
                }
                let fresh_gone = self.args.fresh && !outcome.existed;
                self.show_chip(if fresh_gone { "Saved as a new file" } else { "Saved" }, false);
            }
            None => {}
        }
        match outcome.copied {
            Some(Ok(())) => self.show_chip("Copied", false),
            Some(Err(error)) => {
                eprintln!("denial-markup: copy failed: {error}");
                self.show_chip("Copy failed", true);
            }
            None => {}
        }
        cx.notify();
    }

    /// Copy: the flattened image to the clipboard; nothing on disk.
    pub fn copy(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            return;
        }
        self.run(Then::Copy, cx);
    }

    /// Ctrl+S: saves and stays open.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        self.run(Then::Stay, cx);
    }

    /// ✓: saves, copies and closes. With no marks and no crop it closes and
    /// writes nothing.
    pub fn done(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        if self.crop.is_some() {
            self.exit_crop(true, cx);
        }
        if !self.ready() || !self.doc.dirty() {
            if let Some(dir) = crate::drafts::dir() {
                crate::drafts::forget(&dir, &self.path);
            }
            self.leave(Leave::Done, cx);
            return;
        }
        self.run(Then::Close, cx);
    }

    /// Share's app row: saves, starts the app on the file, and stays.
    pub fn share_to(&mut self, app: App, cx: &mut Context<Self>) {
        self.close_sheet(cx);
        let Some(flatten) = self.flatten_job().filter(|_| !self.busy) else {
            return;
        };
        let path = self.target();
        self.busy = true;
        let job = cx.background_spawn(async move {
            let image = flatten();
            save::write_png(&path, &image).map_err(|error| save::reason(&error))?;
            crate::apps::launch(&app, &path).map_err(|error| format!("{error}."))?;
            Ok::<App, String>(app)
        });
        self.work = Some(cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |editor, cx| {
                editor.busy = false;
                match result {
                    Ok(app) => {
                        if let Some(dir) = crate::drafts::dir().and_then(|d| d.parent().map(|p| p.to_path_buf())) {
                            crate::apps::remember(&dir, &app.id);
                        }
                        editor.show_chip(format!("Opened in {}", app.name), false);
                    }
                    Err(reason) => {
                        editor.saved_to = None;
                        editor.show_chip(format!("Could not save. {reason}"), true);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// ×: with marks it asks first; with none it just closes.
    pub fn close_ask(&mut self, cx: &mut Context<Self>) {
        if self.text.is_some() {
            self.end_text(cx);
        }
        if self.doc.dirty() || self.crop.is_some() {
            self.open_sheet(Sheet::Discard, cx);
        } else {
            self.discard(cx);
        }
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = crate::drafts::dir() {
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
        } else if self.sheet.as_ref().is_some_and(|sheet| !sheet.leaving) {
            self.close_sheet(cx);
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
