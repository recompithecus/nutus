//! Markup as the editor's app: its layout, and the end states Copy, Save,
//! Done and Share. The image is drawn at its own pixel size off the main
//! thread; a failed save keeps the window open with a chip and shakes ✓.

use std::path::PathBuf;
use std::sync::Arc;

use denial_markup_kit::ui::{Host, Leave};
use gpui::{AppContext, Context};
use image::RgbaImage;

use crate::apps::App;
use crate::plan::{K, Plan};
use crate::raster;
use crate::save;

/// Markup, the app the editor works for here.
pub struct Markup;

pub type Editor = denial_markup_kit::ui::Editor<Markup>;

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

/// The image as it will be saved: the crop, redactions in its pixels,
/// the marks, at the image's own size.
fn flatten_job(editor: &Editor) -> Option<impl FnOnce() -> RgbaImage + Send + 'static> {
    let layer = editor.layer.as_ref()?;
    let canvas = layer.canvas().clone();
    let marks = editor.doc.marks.clone();
    let out = editor.doc.out_rect().pixels(editor.doc.width, editor.doc.height)?;
    Some(move || raster::to_rgba(&raster::render(&canvas, &marks, out)))
}

/// The file this session saves to: chosen once, then kept.
fn target(editor: &mut Editor) -> PathBuf {
    if let Some(path) = &editor.saved_to {
        return path.clone();
    }
    let path = save::target(&editor.path, editor.args.fresh, |candidate| candidate.exists());
    editor.saved_to = Some(path.clone());
    path
}

fn run(editor: &mut Editor, then: Then, cx: &mut Context<Editor>) {
    if editor.busy || !editor.ready() {
        return;
    }
    let Some(flatten) = flatten_job(editor) else {
        return;
    };
    let path = (then != Then::Copy).then(|| target(editor));
    let clipboard = Arc::clone(&editor.clipboard);
    let copy = then != Then::Stay;
    editor.busy = true;
    let job = cx.background_spawn(async move {
        let image = flatten();
        let existed = path.as_ref().is_some_and(|path| path.exists());
        let saved = path.map(|path| save::write_png(&path, &image).map(|()| path).map_err(|error| save::reason(&error)));
        let failed = matches!(saved, Some(Err(_)));
        let copied = (copy && !failed).then(|| save::png_bytes(&image).and_then(|png| clipboard.copy_png(&png)));
        Outcome { saved, copied, existed }
    });
    editor.work = Some(cx.spawn(async move |this, cx| {
        let outcome = job.await;
        let _ = this.update(cx, |editor, cx| finished(editor, then, outcome, cx));
    }));
    cx.notify();
}

fn finished(editor: &mut Editor, then: Then, outcome: Outcome, cx: &mut Context<Editor>) {
    editor.busy = false;
    match outcome.saved {
        Some(Err(reason)) => {
            editor.saved_to = None;
            editor.show_chip(format!("Could not save. {reason}"), true);
            editor.shake.start(&editor.look);
            cx.notify();
            return;
        }
        Some(Ok(path)) => {
            if let Some(dir) = crate::drafts::dir() {
                crate::drafts::forget(&dir, &editor.path);
            }
            if then == Then::Close {
                if let Some(Err(error)) = &outcome.copied {
                    eprintln!("denial-markup: copy failed: {error}");
                }
                save::print_report(Some(&path), editor.doc.has_redaction());
                editor.leave(Leave::Done, cx);
                return;
            }
            let fresh_gone = editor.args.fresh && !outcome.existed;
            editor.show_chip(if fresh_gone { "Saved as a new file" } else { "Saved" }, false);
        }
        None => {}
    }
    match outcome.copied {
        Some(Ok(())) => editor.show_chip("Copied", false),
        Some(Err(error)) => {
            eprintln!("denial-markup: copy failed: {error}");
            editor.show_chip("Copy failed", true);
        }
        None => {}
    }
    cx.notify();
}

impl Host for Markup {
    const NAME: &'static str = "Markup";
    const STATE: &'static str = "denial-markup";
    const DESKTOP_ID: &'static str = "org.denialwm.Markup.desktop";
    const FIND_PRIVATE: bool = true;
    type Opened = ();

    fn decode(path: &std::path::Path) -> Result<(RgbaImage, ()), String> {
        denial_markup_kit::ui::host::decode_image(path).map(|image| (image, ()))
    }

    fn plan(&self, w: f32, h: f32, editing_text: bool, k: &K) -> Plan {
        crate::plan::plan(w, h, editing_text, k)
    }

    /// Copy: the flattened image to the clipboard; nothing on disk.
    fn copy(editor: &mut Editor, cx: &mut Context<Editor>) {
        if editor.text.is_some() {
            return;
        }
        run(editor, Then::Copy, cx);
    }

    /// Ctrl+S: saves and stays open.
    fn save(editor: &mut Editor, cx: &mut Context<Editor>) {
        if editor.text.is_some() {
            editor.end_text(cx);
        }
        run(editor, Then::Stay, cx);
    }

    /// ✓: saves, copies and closes. With no marks and no crop it closes and
    /// writes nothing.
    fn done(editor: &mut Editor, cx: &mut Context<Editor>) {
        if editor.text.is_some() {
            editor.end_text(cx);
        }
        if editor.crop.is_some() {
            editor.exit_crop(true, cx);
        }
        if !editor.ready() || !editor.doc.dirty() {
            if let Some(dir) = crate::drafts::dir() {
                crate::drafts::forget(&dir, &editor.path);
            }
            editor.leave(Leave::Done, cx);
            return;
        }
        run(editor, Then::Close, cx);
    }

    /// Share's app row: saves, starts the app on the file, and stays.
    fn share_to(editor: &mut Editor, app: App, cx: &mut Context<Editor>) {
        editor.close_sheet(cx);
        let Some(flatten) = flatten_job(editor).filter(|_| !editor.busy) else {
            return;
        };
        let path = target(editor);
        editor.busy = true;
        let job = cx.background_spawn(async move {
            let image = flatten();
            save::write_png(&path, &image).map_err(|error| save::reason(&error))?;
            crate::apps::launch(&app, &path).map_err(|error| format!("{error}."))?;
            Ok::<App, String>(app)
        });
        editor.work = Some(cx.spawn(async move |this, cx| {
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
}
