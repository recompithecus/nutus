//! The end states: Done, Share, Copy and Ctrl+S, and the save they share.
//! A save runs off the main thread; one that encodes shows a sheet with
//! its progress after 400 ms. A failed save keeps the window open with a
//! chip and shakes ✓; a cancelled one writes nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use denial_markup_kit::apps::App;
use denial_markup_kit::ui::Leave;
use denial_markup_kit::ui::sheets::Sheet;
use gpui::{AppContext, Context};

use super::app::{Editor, extra, kept};
use super::playback;
use crate::files;
use crate::media::export::{Failure, Job, Kind, Progress};

/// A save shows its sheet once it has run this long.
const SHEET_AFTER: Duration = Duration::from_millis(400);
/// The save sheet, among the editor's sheets.
pub const SAVING_SHEET: u8 = 0;

/// What Share makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShareKind {
    #[default]
    Video,
    Gif,
}

impl ShareKind {
    pub fn kind(self) -> Kind {
        match self {
            ShareKind::Video => Kind::Video,
            ShareKind::Gif => Kind::Gif,
        }
    }

    /// The types an app must open to be offered.
    pub fn mimes(self) -> &'static [&'static str] {
        match self {
            ShareKind::Video => &["video/mp4", "video/*"],
            ShareKind::Gif => &["image/gif", "image/*"],
        }
    }
}

/// What follows a finished save.
#[derive(Clone)]
enum Then {
    /// ✓: copy the file, report, close.
    Close,
    /// Ctrl+S: stay open.
    Stay,
    /// Copy video, Copy GIF, Ctrl+C: the file to the clipboard.
    Copy,
    /// A Share row: start the app on the file.
    Open(App),
}

/// A save under way.
pub struct Saving {
    pub progress: Arc<Progress>,
    pub kind: Kind,
    pub started: Instant,
    /// It encodes, so it may take time and show its sheet.
    encodes: bool,
}

impl Saving {
    /// "About 5 s left", from how far the save is; "Almost done" under a
    /// second or before the first frames tell.
    pub fn left(&self, now: Instant) -> String {
        left_words(self.progress.share(), now.saturating_duration_since(self.started).as_secs_f32())
    }
}

/// The words under the progress bar after `elapsed` seconds at `share`.
pub fn left_words(share: f32, elapsed: f32) -> String {
    if share <= 0.02 {
        return "Starting".into();
    }
    let left = elapsed * (1.0 - share) / share;
    if left < 1.0 { "Almost done".into() } else { format!("About {} s left", left.round() as u32) }
}

/// The save of the clip as it is now.
pub fn job(editor: &Editor, kind: Kind, target: PathBuf) -> Option<Job> {
    let info = editor.host.info()?;
    let extra = extra(editor);
    Some(Job {
        source: editor.path.clone(),
        target,
        info: (**info).clone(),
        kept: kept(editor),
        sound: extra.sound,
        crop: editor.doc.crop.and_then(|crop| crop.pixels(editor.doc.width, editor.doc.height)),
        scene: playback::scene(editor),
        kind,
    })
}

/// The file a save that stays open writes: never the recording itself,
/// which the editor still reads. Chosen once, then kept.
fn side_target(editor: &mut Editor, kind: Kind) -> PathBuf {
    match kind {
        Kind::Gif => files::gif_target(&editor.path),
        Kind::Video => {
            if let Some(path) = &editor.saved_to {
                return path.clone();
            }
            let path = files::video_target(&editor.path, false, |candidate| candidate.exists());
            editor.saved_to = Some(path.clone());
            path
        }
    }
}

fn settle_edits(editor: &mut Editor, cx: &mut Context<Editor>) -> bool {
    if editor.busy || !editor.ready() || editor.host.info().is_none() {
        return false;
    }
    playback::pause(editor, cx);
    if editor.text.is_some() {
        editor.end_text(cx);
    }
    if editor.crop.is_some() {
        editor.exit_crop(true, cx);
    }
    true
}

fn start(editor: &mut Editor, job: Job, then: Then, cx: &mut Context<Editor>) {
    let progress = Arc::new(Progress::default());
    editor.busy = true;
    editor.close_pop();
    editor.host.saving = Some(Saving { progress: progress.clone(), kind: job.kind, started: Instant::now(), encodes: job.encodes() });
    let target = job.target.clone();
    let run = cx.background_spawn(async move { job.run(&progress) });
    editor.work = Some(cx.spawn(async move |this, cx| {
        let result = run.await;
        let _ = this.update(cx, |editor, cx| finished(editor, result, target, then, cx));
    }));
    cx.notify();
}

fn finished(editor: &mut Editor, result: Result<(), Failure>, target: PathBuf, then: Then, cx: &mut Context<Editor>) {
    editor.busy = false;
    editor.host.saving = None;
    if matches!(editor.sheet.as_ref().map(|sheet| sheet.kind), Some(Sheet::App(_))) {
        editor.close_sheet(cx);
    }
    cx.notify();
    match result {
        Err(Failure::Cancelled) => return editor.show_chip("Not saved", false),
        Err(Failure::Failed(reason)) => {
            editor.saved_to = None;
            let reason = reason.trim_end_matches('.');
            editor.show_chip(format!("Could not save. {reason}."), true);
            editor.shake.start(&editor.look);
            return;
        }
        Ok(()) => {}
    }
    let gif = target.extension().is_some_and(|ext| ext == "gif");
    if gif {
        // The shell learns of the GIF beside the video.
        denial_markup_kit::save::print_report(Some(&target), false);
    }
    match then {
        Then::Close => {
            if let Some(dir) = denial_markup_kit::drafts::dir_for("denial-clip") {
                denial_markup_kit::drafts::forget(&dir, &editor.path);
            }
            if let Err(error) = files::copy_file(&target) {
                eprintln!("denial-clip: copy failed: {error}");
            }
            denial_markup_kit::save::print_report(Some(&target), editor.doc.has_redaction());
            editor.leave(Leave::Done, cx);
        }
        Then::Stay => editor.show_chip("Saved", false),
        Then::Copy => match files::copy_file(&target) {
            Ok(()) => editor.show_chip("Copied", false),
            Err(error) => {
                eprintln!("denial-clip: copy failed: {error}");
                editor.show_chip("Copy failed", true);
            }
        },
        Then::Open(app) => match denial_markup_kit::apps::launch(&app, &target) {
            Ok(()) => {
                if let Some(state) = denial_markup_kit::drafts::dir_for("denial-clip").and_then(|dir| dir.parent().map(Path::to_path_buf)) {
                    denial_markup_kit::apps::remember(&state, &app.id);
                }
                editor.show_chip(format!("Opened in {}", app.name), false);
            }
            Err(error) => editor.show_chip(format!("Could not open {}. {error}.", app.name), true),
        },
    }
}

/// ✓: saves the video, puts the file on the clipboard and closes. With
/// nothing changed it closes and writes nothing. A fresh recording is
/// written over; any other file gets an `-edited` sibling.
pub fn done(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.host.info().is_none() && !editor.busy {
        // It never opened: nothing to save.
        return editor.leave(Leave::Done, cx);
    }
    if !settle_edits(editor, cx) {
        return;
    }
    let target = files::video_target(&editor.path, editor.args.fresh, |candidate| candidate.exists());
    let Some(job) = job(editor, Kind::Video, target) else {
        return;
    };
    if job.unchanged() {
        if let Some(dir) = denial_markup_kit::drafts::dir_for("denial-clip") {
            denial_markup_kit::drafts::forget(&dir, &editor.path);
        }
        return editor.leave(Leave::Done, cx);
    }
    start(editor, job, Then::Close, cx);
}

fn side_save(editor: &mut Editor, kind: Kind, then: Then, cx: &mut Context<Editor>) {
    if !settle_edits(editor, cx) {
        return;
    }
    let target = side_target(editor, kind);
    if let Some(job) = job(editor, kind, target) {
        start(editor, job, then, cx);
    }
}

/// Ctrl+S: saves the video beside the recording and stays.
pub fn save(editor: &mut Editor, cx: &mut Context<Editor>) {
    side_save(editor, Kind::Video, Then::Stay, cx);
}

/// Ctrl+C: saves, then copies the file.
pub fn copy(editor: &mut Editor, cx: &mut Context<Editor>) {
    side_save(editor, Kind::Video, Then::Copy, cx);
}

/// Share's Copy row: what the sheet's choice makes, to the clipboard.
pub fn share_copy(editor: &mut Editor, cx: &mut Context<Editor>) {
    editor.close_sheet(cx);
    let kind = editor.host.share_kind.kind();
    side_save(editor, kind, Then::Copy, cx);
}

/// Share's app row: saves, then starts the app on the file.
pub fn share_to(editor: &mut Editor, app: App, cx: &mut Context<Editor>) {
    editor.close_sheet(cx);
    let kind = editor.host.share_kind.kind();
    side_save(editor, kind, Then::Open(app), cx);
}

/// Cancel, Back, Esc on the save sheet: nothing is written.
pub fn cancel(editor: &mut Editor) {
    if let Some(saving) = &editor.host.saving {
        saving.progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// Before each frame: a save that encodes and has run 400 ms shows its
/// sheet.
pub fn tick(editor: &mut Editor, now: Instant, cx: &mut Context<Editor>) {
    let Some(saving) = &editor.host.saving else {
        return;
    };
    let due = saving.encodes && now.saturating_duration_since(saving.started) >= SHEET_AFTER;
    if due && editor.sheet.as_ref().is_none_or(|sheet| sheet.leaving) {
        editor.open_sheet(Sheet::App(SAVING_SHEET), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_follows_the_frames_written() {
        assert_eq!(left_words(0.0, 0.3), "Starting");
        assert_eq!(left_words(0.25, 2.0), "About 6 s left");
        assert_eq!(left_words(0.5, 5.0), "About 5 s left");
        assert_eq!(left_words(0.9, 5.0), "Almost done");
    }

    #[test]
    fn share_offers_apps_for_the_type_it_makes() {
        assert!(ShareKind::Video.mimes().contains(&"video/mp4"));
        assert!(ShareKind::Gif.mimes().contains(&"image/gif") && !ShareKind::Gif.mimes().contains(&"video/mp4"));
    }
}
