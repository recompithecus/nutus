//! Playing and scrubbing. While the picture moves, a thread reads the
//! recording's frames and draws the marks over each with `compose`, the
//! function the save uses. When it comes to rest, the frame under the
//! playhead becomes the editor's picture at its own size, and the marks
//! that show then are drawn over it as in Markup.

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::Instant;

use gpui::{AppContext, Context, Keystroke, RenderImage};
use image::{Frame, RgbaImage};

use super::app::{Editor, extra, kept};
use crate::compose::{Scene, compose};
use crate::media::decode::{Frames, frame, scaled_size};
use crate::media::probe::Info;

/// Frames are decoded for playback with their longer side at most this,
/// px: about what a phone's screen shows of a recording of its own size.
const PREVIEW_SIDE: f32 = 1344.0;

/// A run of playback.
pub struct Playing {
    /// The recording's time when the first frame showed.
    from: f64,
    /// When the first frame showed; none until it arrives.
    started: Option<Instant>,
    frames: Receiver<(usize, Arc<RenderImage>)>,
    next: Option<(usize, Arc<RenderImage>)>,
    /// The frame the clock is at: the reader skips frames behind it.
    wanted: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    sound: Option<Child>,
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut sound) = self.sound.take() {
            let _ = sound.kill();
            let _ = sound.wait();
        }
    }
}

fn preview_scale(info: &Info) -> f32 {
    (PREVIEW_SIDE / info.width.max(info.height) as f32).min(1.0)
}

/// What is drawn over the frames now.
pub fn scene(editor: &Editor) -> Scene {
    Scene { marks: editor.doc.marks.clone(), spans: extra(editor).spans, px_per_lp: editor.px_per_lp(), font: editor.font.clone() }
}

/// Straight RGBA as GPUI takes pictures.
fn render_image(mut picture: RgbaImage) -> Arc<RenderImage> {
    for pixel in picture.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(picture)]))
}

fn show(editor: &mut Editor, image: Arc<RenderImage>) {
    if let Some(old) = editor.host.backdrop.replace(image) {
        editor.retired.push(old);
    }
}

/// The recording's sound from `from` for `length` seconds, through
/// `ffmpeg`'s PulseAudio output. None where that cannot start: the
/// preview then plays silent.
fn play_sound(path: &std::path::Path, from: f64, length: f64) -> Option<Child> {
    Command::new("ffmpeg")
        .args(["-v", "quiet", "-nostdin", "-ss", &format!("{from:.3}"), "-t", &format!("{length:.3}"), "-i"])
        .arg(path)
        .args(["-vn", "-f", "pulse", "-name", "Clip", "default"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

pub fn toggle(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.host.playing.is_some() { pause(editor, cx) } else { play(editor, cx) }
}

/// Plays from the playhead to the trim's end; from the trim's start when
/// the playhead is at the end.
pub fn play(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Some(info) = editor.host.info().cloned() else {
        return;
    };
    if editor.host.playing.is_some() || editor.host.saving.is_some() || !editor.ready() {
        return;
    }
    if editor.text.is_some() {
        editor.end_text(cx);
    }
    if editor.crop.is_some() {
        editor.exit_crop(true, cx);
    }
    editor.select(None);
    let [start, end] = kept(editor);
    let last_frame = info.frame_at(end - 1e-6);
    if info.frame_at(editor.host.playhead) >= last_frame {
        editor.host.playhead = start;
    }
    let from = editor.host.playhead;
    let first = info.frame_at(from);
    let scale = preview_scale(&info);
    let size = scaled_size(&info, scale);
    let whole = (0, 0, size.0, size.1);
    let scene = scene(editor);
    let path = editor.path.clone();
    let (sender, frames) = sync_channel(2);
    let wanted = Arc::new(AtomicUsize::new(first));
    let stop = Arc::new(AtomicBool::new(false));
    let (reader_wanted, reader_stop, reader_info) = (wanted.clone(), stop.clone(), info.clone());
    std::thread::spawn(move || {
        let Ok(mut source) = Frames::open(&path, &reader_info, first, None, size) else {
            return;
        };
        while !reader_stop.load(Ordering::Relaxed) {
            let index = source.at;
            if index > last_frame {
                break;
            }
            let Some(frame) = source.next() else {
                break;
            };
            // Behind the clock: read past it without drawing.
            if index < reader_wanted.load(Ordering::Relaxed) {
                continue;
            }
            let picture = compose(Arc::new(frame), &scene, reader_info.frames[index], scale, whole, true);
            if sender.send((index, render_image(picture))).is_err() {
                break;
            }
        }
    });
    let sound = (info.sound && extra(editor).sound).then(|| play_sound(&editor.path, from, end - from)).flatten();
    editor.host.playing = Some(Playing { from, started: None, frames, next: None, wanted, stop, sound });
    cx.notify();
}

/// Stops, and brings the frame under the playhead to rest.
pub fn pause(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.host.playing.take().is_some() {
        editor.host.hold = true;
        rest(editor, cx);
    }
}

/// Before each frame while playing: the playhead follows the clock, and
/// the newest frame at or before it shows.
pub fn tick(editor: &mut Editor, now: Instant, cx: &mut Context<Editor>) {
    let Some(info) = editor.host.info().cloned() else {
        return;
    };
    let end = kept(editor)[1];
    let Some(playing) = &mut editor.host.playing else {
        return;
    };
    let at = playing.started.map_or(playing.from, |started| playing.from + now.saturating_duration_since(started).as_secs_f64());
    let target = info.frame_at(at);
    playing.wanted.store(target, Ordering::Relaxed);
    let mut newest = None;
    let mut ended = false;
    loop {
        if playing.next.is_none() {
            match playing.frames.try_recv() {
                Ok(frame) => playing.next = Some(frame),
                Err(TryRecvError::Disconnected) => ended = true,
                Err(TryRecvError::Empty) => {}
            }
        }
        match playing.next.take() {
            // The first frame starts the clock.
            Some(frame) if playing.started.is_none() => {
                playing.started = Some(now);
                newest = Some(frame.1);
            }
            Some(frame) if frame.0 <= target => {
                if let Some(late) = newest.replace(frame.1) {
                    editor.retired.push(late);
                }
            }
            Some(frame) => {
                playing.next = Some(frame);
                break;
            }
            None => break,
        }
    }
    if let Some(image) = newest {
        show(editor, image);
    }
    editor.host.playhead = at.min(end);
    if at >= end || (ended && editor.host.playing.as_ref().is_some_and(|playing| playing.next.is_none())) {
        editor.host.playhead = end;
        pause(editor, cx);
    }
}

/// The frame under the playhead becomes the editor's picture.
pub fn rest(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Some(info) = editor.host.info().cloned() else {
        return;
    };
    let index = info.frame_at(editor.host.playhead.min(kept(editor)[1] - 1e-6).max(0.0));
    editor.host.rest_turn += 1;
    if index == editor.host.rested {
        editor.host.hold = false;
        editor.host.rest = None;
        // The marks that show at this time may be others.
        editor.sync_layer(cx);
        cx.notify();
        return;
    }
    let turn = editor.host.rest_turn;
    let path = editor.path.clone();
    let decode = cx.background_spawn(async move { frame(&path, &info, index, (info.width, info.height)) });
    editor.host.rest = Some(cx.spawn(async move |this, cx| {
        let decoded = decode.await;
        let _ = this.update(cx, |editor, cx| {
            if editor.host.rest_turn != turn {
                return;
            }
            editor.host.hold = false;
            match decoded {
                Ok(picture) => {
                    editor.host.rested = index;
                    editor.set_base(Arc::new(picture), cx);
                }
                Err(reason) => editor.show_chip(format!("Could not read the frame. {reason}"), true),
            }
            cx.notify();
        });
    }));
}

/// Moves the playhead to `t` inside the trim and brings its frame to rest.
pub fn seek(editor: &mut Editor, t: f64, cx: &mut Context<Editor>) {
    editor.host.playing = None;
    let [a, b] = kept(editor);
    editor.host.playhead = t.clamp(a, b);
    rest(editor, cx);
    cx.notify();
}

/// While a finger scrubs: the picture at frame `index`, at the preview's
/// size, as soon as the one before it is made. Only the newest is kept.
pub fn preview(editor: &mut Editor, index: usize, cx: &mut Context<Editor>) {
    if editor.host.preview_busy {
        editor.host.preview_next = Some(index);
        return;
    }
    let Some(info) = editor.host.info().cloned() else {
        return;
    };
    editor.host.preview_busy = true;
    let scale = preview_scale(&info);
    let size = scaled_size(&info, scale);
    let scene = scene(editor);
    let path = editor.path.clone();
    let made = cx.background_spawn(async move {
        let picture = frame(&path, &info, index, size).ok()?;
        // Paused on a frame, a live mark shows whole.
        Some(render_image(compose(Arc::new(picture), &scene, info.frames[index], scale, (0, 0, size.0, size.1), false)))
    });
    cx.spawn(async move |this, cx| {
        let image = made.await;
        let _ = this.update(cx, |editor, cx| {
            editor.host.preview_busy = false;
            if let Some(image) = image {
                show(editor, image);
            }
            if let Some(next) = editor.host.preview_next.take().filter(|next| *next != index) {
                preview(editor, next, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Sound on or off: one undo step. Off mutes the preview and drops the
/// track from the saved file.
pub fn toggle_sound(editor: &mut Editor, cx: &mut Context<Editor>) {
    if !editor.host.info().is_some_and(|info| info.sound) {
        return;
    }
    pause(editor, cx);
    let before = editor.doc.snapshot();
    let mut extra = extra(editor);
    extra.sound = !extra.sound;
    let on = extra.sound;
    extra.put(&mut editor.doc);
    editor.doc.commit(before);
    editor.show_chip(if on { "Sound on" } else { "Sound off" }, false);
    cx.notify();
}

/// One frame back or on, or `seconds` when not zero.
fn step(editor: &mut Editor, forward: bool, seconds: f64, cx: &mut Context<Editor>) {
    let Some(info) = editor.host.info().cloned() else {
        return;
    };
    let playhead = editor.host.playhead;
    let to = if seconds > 0.0 {
        playhead + if forward { seconds } else { -seconds }
    } else {
        let index = info.frame_at(playhead);
        let next = if forward { (index + 1).min(info.frames.len() - 1) } else { index.saturating_sub(1) };
        info.frames[next]
    };
    seek(editor, to, cx);
}

/// Clip's keys; true when the key was one of them.
pub fn key(editor: &mut Editor, key: &Keystroke, cx: &mut Context<Editor>) -> bool {
    let m = &key.modifiers;
    if m.control || m.platform || !editor.ready() {
        return false;
    }
    match key.key.as_str() {
        // The editor also takes Space, held with a drag, as its pan.
        "space" => {
            if !editor.space {
                toggle(editor, cx);
            }
            return false;
        }
        "left" | "right" if editor.sel.is_none() => step(editor, key.key == "right", if m.shift { 1.0 } else { 0.0 }, cx),
        "home" => seek(editor, kept(editor)[0], cx),
        "end" => seek(editor, kept(editor)[1], cx),
        "i" => super::track::edge_to_playhead(editor, true, cx),
        "o" => super::track::edge_to_playhead(editor, false, cx),
        "s" => toggle_sound(editor, cx),
        _ => return false,
    }
    true
}
