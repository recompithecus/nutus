//! Writing the clip: a copy of the streams when only the trim or the sound
//! changed, else every frame composed and encoded again; or a GIF. `ffmpeg`
//! reads the frames with their own times from a pipe (`mkv`), so a
//! recording with dropped frames keeps its timing.
//!
//! A file is written as `<name>.partial` and renamed, whole or not at all.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use denial_markup_kit::save::partial;

use super::decode::{Frames, spawn_error};
use super::mkv;
use super::probe::Info;
use crate::compose::{Scene, compose};
use crate::model::Span;

/// A GIF's frames a second, and its longer side at most, px.
pub const GIF_FPS: f64 = 12.0;
pub const GIF_SIDE: u32 = 720;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Video,
    Gif,
}

/// One save.
#[derive(Clone)]
pub struct Job {
    pub source: PathBuf,
    pub target: PathBuf,
    pub info: Info,
    /// What is kept of the recording.
    pub kept: Span,
    /// Keep the sound track, when there is one.
    pub sound: bool,
    /// The crop in the recording's pixels.
    pub crop: Option<(u32, u32, u32, u32)>,
    pub scene: Scene,
    pub kind: Kind,
}

/// How far a save is, and the way to stop it.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub cancel: AtomicBool,
}

impl Progress {
    /// The share of the frames written.
    pub fn share(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 { 0.0 } else { (self.done.load(Ordering::Relaxed) as f32 / total as f32).min(1.0) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    Failed(String),
}

impl From<String> for Failure {
    fn from(reason: String) -> Self {
        Failure::Failed(reason)
    }
}

fn text(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Job {
    /// Must every frame be encoded? Not for a trim or the sound alone.
    pub fn encodes(&self) -> bool {
        self.kind == Kind::Gif || !self.scene.marks.is_empty() || self.crop.is_some()
    }

    /// Nothing changed: the save would write the recording as it is.
    pub fn unchanged(&self) -> bool {
        !self.encodes() && self.kept[0] <= 0.0 && self.kept[1] >= self.info.length && (self.sound || !self.info.sound)
    }

    pub fn length(&self) -> f64 {
        (self.kept[1] - self.kept[0]).max(0.0)
    }

    /// The part of each frame that is saved: the crop or the whole, with
    /// an even width and height, as H.264 needs.
    pub fn region(&self) -> (u32, u32, u32, u32) {
        let (x, y, w, h) = self.crop.unwrap_or((0, 0, self.info.width, self.info.height));
        (x, y, (w & !1).max(2), (h & !1).max(2))
    }

    /// The frames a save reads: from the one on screen at the kept span's
    /// start to the last that starts before its end.
    pub fn frames(&self) -> std::ops::RangeInclusive<usize> {
        let first = self.info.frame_at(self.kept[0]);
        let last = self.info.frames.partition_point(|at| *at < self.kept[1] - 1e-9).saturating_sub(1).max(first);
        first..=last
    }

    /// When each read frame shows in the saved clip, from 0. Where the last
    /// frame is held long (the recorder dropped identical frames), it is
    /// written twice more near the end, so the file is as long as the trim.
    pub fn times(&self) -> Vec<(usize, f64)> {
        let frames = self.frames();
        let mut out: Vec<(usize, f64)> = frames.clone().map(|index| (index, (self.info.frames[index] - self.kept[0]).max(0.0))).collect();
        let usual = if out.len() > 1 { (out[out.len() - 1].1 - out[0].1) / (out.len() - 1) as f64 } else { 1.0 / 30.0 };
        let step = usual.clamp(1.0 / 120.0, 0.1);
        let (last, at) = out[out.len() - 1];
        let end = self.length();
        if end - at > 2.5 * step {
            out.push((last, end - 2.0 * step));
            out.push((last, end - step));
        }
        out
    }

    /// `ffmpeg`'s arguments for a copy of the kept span's streams.
    pub fn copy_arguments(&self, to: &Path) -> Vec<String> {
        let mut args = text(&["-v", "error", "-nostdin", "-y"]);
        if self.kept[0] > 0.0 {
            args.extend(["-ss".into(), format!("{:.6}", self.kept[0])]);
        }
        if self.kept[1] < self.info.length {
            args.extend(["-to".into(), format!("{:.6}", self.kept[1])]);
        }
        args.extend(["-i".into(), path_text(&self.source), "-map".into(), "0:v:0".into()]);
        if self.sound && self.info.sound {
            args.extend(text(&["-map", "0:a:0"]));
        }
        args.extend(text(&["-c", "copy", "-movflags", "+faststart", "-f", "mp4"]));
        args.push(path_text(to));
        args
    }

    /// `ffmpeg`'s arguments to encode the composed frames it reads from
    /// its input pipe, with the kept span's sound copied beside them.
    pub fn encode_arguments(&self, to: &Path) -> Vec<String> {
        let mut args = text(&["-v", "error", "-y", "-f", "matroska", "-i", "pipe:0"]);
        let sound = self.sound && self.info.sound;
        if sound {
            args.extend(["-ss".into(), format!("{:.6}", self.kept[0]), "-t".into(), format!("{:.6}", self.length()), "-i".into(), path_text(&self.source)]);
        }
        args.extend(text(&["-map", "0:v:0"]));
        if sound {
            args.extend(text(&["-map", "1:a:0", "-c:a", "copy"]));
        }
        // H.264 as any player takes it; the colours named, so they are
        // read back as they were written; no reordered frames, so the
        // track states its true length even where a frame is held long.
        args.extend(text(&[
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-bf", "0", "-pix_fmt", "yuv420p",
            "-vf", "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
            "-fps_mode", "passthrough", "-video_track_timescale", "90000", "-movflags", "+faststart", "-f", "mp4",
        ]));
        args.push(path_text(to));
        args
    }

    /// The size a GIF's frames are composed at: the longer side of what is
    /// saved at most `GIF_SIDE`. The scale, the frame's size and the part.
    pub fn gif_size(&self) -> (f32, (u32, u32), (u32, u32, u32, u32)) {
        let (x, y, w, h) = self.region();
        let scale = (GIF_SIDE as f32 / w.max(h) as f32).min(1.0);
        if scale >= 1.0 {
            return (1.0, (self.info.width, self.info.height), (x, y, w, h));
        }
        let size = super::decode::scaled_size(&self.info, scale);
        let s = |n: u32| (n as f32 * scale).floor() as u32;
        let part = (s(x).min(size.0 - 2), s(y).min(size.1 - 2), s(w).max(2), s(h).max(2));
        (scale, size, (part.0, part.1, part.2.min(size.0 - part.0), part.3.min(size.1 - part.1)))
    }

    pub fn gif_arguments(&self, size: (u32, u32), to: &Path) -> Vec<String> {
        let mut args = text(&["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"]);
        args.extend(["-s".into(), format!("{}x{}", size.0, size.1), "-r".into(), format!("{GIF_FPS}"), "-i".into(), "pipe:0".into()]);
        args.extend(text(&["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle", "-f", "gif"]));
        args.push(path_text(to));
        args
    }

    /// The recording's frame on screen at each of a GIF's frames.
    pub fn gif_frames(&self) -> Vec<(usize, f64)> {
        let count = (self.length() * GIF_FPS).ceil().max(1.0) as usize;
        (0..count)
            .map(|k| {
                let t = self.kept[0] + k as f64 / GIF_FPS;
                (self.info.frame_at(t), t)
            })
            .collect()
    }

    /// Runs the save. Blocks; call it off the main thread.
    pub fn run(&self, progress: &Progress) -> Result<(), Failure> {
        let to = partial(&self.target);
        let result = if !self.encodes() {
            progress.total.store(1, Ordering::Relaxed);
            let done = finish(spawn(&self.copy_arguments(&to), Stdio::null())?);
            progress.done.store(1, Ordering::Relaxed);
            done
        } else if self.kind == Kind::Gif {
            self.write_gif(&to, progress)
        } else {
            self.write_video(&to, progress)
        };
        let result = result.and_then(|()| std::fs::rename(&to, &self.target).map_err(|error| Failure::Failed(denial_markup_kit::save::reason(&error))));
        if result.is_err() {
            let _ = std::fs::remove_file(&to);
        }
        result
    }

    fn write_video(&self, to: &Path, progress: &Progress) -> Result<(), Failure> {
        let times = self.times();
        let frames = self.frames();
        progress.total.store(times.len(), Ordering::Relaxed);
        let region = self.region();
        let size = (self.info.width, self.info.height);
        let mut source = Frames::open(&self.source, &self.info, *frames.start(), Some(frames.clone().count()), size)?;
        let mut encoder = spawn(&self.encode_arguments(to), Stdio::piped())?;
        let mut pipe = encoder.stdin.take().ok_or_else(|| "ffmpeg took no input".to_owned())?;
        super::decode::widen_pipe(&pipe);
        let written = (|| -> Result<(), Failure> {
            pipe.write_all(&mkv::head(region.2, region.3)).map_err(broken)?;
            let mut held: Option<(usize, image::RgbaImage)> = None;
            let end = self.length();
            for (position, &(index, at)) in times.iter().enumerate() {
                let lasts = times.get(position + 1).map_or(end, |next| next.1) - at;
                if progress.cancel.load(Ordering::Relaxed) {
                    return Err(Failure::Cancelled);
                }
                if held.as_ref().is_none_or(|(have, _)| *have != index) {
                    let frame = source.next().ok_or_else(|| "The recording ended early".to_owned())?;
                    // A mark shows by the time its frame is on screen.
                    let t = self.info.frames[index].max(self.kept[0]);
                    held = Some((index, compose(Arc::new(frame), &self.scene, t, 1.0, region, true)));
                }
                let (_, picture) = held.as_ref().expect("a frame was just composed");
                mkv::write_frame(&mut pipe, at, lasts, picture.as_raw()).map_err(broken)?;
                progress.done.fetch_add(1, Ordering::Relaxed);
            }
            Ok(())
        })();
        drop(pipe);
        settle(written, encoder)
    }

    fn write_gif(&self, to: &Path, progress: &Progress) -> Result<(), Failure> {
        let picks = self.gif_frames();
        progress.total.store(picks.len(), Ordering::Relaxed);
        let (scale, size, part) = self.gif_size();
        let first = picks[0].0;
        let mut source = Frames::open(&self.source, &self.info, first, None, size)?;
        let mut encoder = spawn(&self.gif_arguments((part.2, part.3), to), Stdio::piped())?;
        let mut pipe = encoder.stdin.take().ok_or_else(|| "ffmpeg took no input".to_owned())?;
        super::decode::widen_pipe(&pipe);
        let written = (|| -> Result<(), Failure> {
            let mut held: Option<(usize, Arc<image::RgbaImage>)> = None;
            for (index, t) in picks {
                if progress.cancel.load(Ordering::Relaxed) {
                    return Err(Failure::Cancelled);
                }
                while held.as_ref().is_none_or(|(have, _)| *have < index) {
                    let at = source.at;
                    let frame = source.next().ok_or_else(|| "The recording ended early".to_owned())?;
                    held = Some((at, Arc::new(frame)));
                }
                let (_, frame) = held.as_ref().expect("a frame was just read");
                let picture = compose(frame.clone(), &self.scene, t, scale, part, true);
                pipe.write_all(picture.as_raw()).map_err(broken)?;
                progress.done.fetch_add(1, Ordering::Relaxed);
            }
            Ok(())
        })();
        drop(pipe);
        settle(written, encoder)
    }
}

fn broken(error: std::io::Error) -> Failure {
    Failure::Failed(format!("ffmpeg stopped: {error}"))
}

fn spawn(args: &[String], stdin: Stdio) -> Result<Child, Failure> {
    Command::new("ffmpeg").args(args).stdin(stdin).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|error| Failure::Failed(spawn_error("ffmpeg", &error)))
}

/// Waits for `ffmpeg`; a failure is its last line.
fn finish(child: Child) -> Result<(), Failure> {
    let output = child.wait_with_output().map_err(|error| Failure::Failed(error.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(Failure::Failed(said.lines().last().map_or_else(|| "ffmpeg failed".to_owned(), |line| line.trim().to_owned())))
}

/// After the frames: a cancelled or failed write stops `ffmpeg`; else its
/// own end decides.
fn settle(written: Result<(), Failure>, mut encoder: Child) -> Result<(), Failure> {
    match written {
        Ok(()) => finish(encoder),
        Err(Failure::Cancelled) => {
            let _ = encoder.kill();
            let _ = encoder.wait();
            Err(Failure::Cancelled)
        }
        // A broken pipe: `ffmpeg` says why.
        Err(failure) => finish(encoder).and(Err(failure)),
    }
}

/// How long a save may take, in seconds: a guess from a desk's speed, about
/// a third of the clip's length for a video; the phone's is not measured.
pub fn estimate_seconds(job: &Job) -> f64 {
    if !job.encodes() {
        return 0.0;
    }
    let pixels = (job.region().2 * job.region().3) as f64 / (1216.0 * 2688.0);
    match job.kind {
        Kind::Video => (0.35 * job.length() * pixels.max(0.2)).max(1.0),
        Kind::Gif => (0.06 * job.length()).max(1.0),
    }
}

/// The saved file's size, as a guess: the recording's own bytes a second
/// for a video, 0.17 MB a second for a GIF (the sample's).
pub fn estimate_bytes(job: &Job) -> u64 {
    match job.kind {
        Kind::Video => (job.info.bytes as f64 * job.length() / job.info.length.max(1e-6)) as u64,
        Kind::Gif => (170_000.0 * job.length()) as u64,
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
