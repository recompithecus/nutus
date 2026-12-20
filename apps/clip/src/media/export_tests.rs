//! The save's plan (which frames, when, with which arguments), and real
//! saves of a generated recording, checked by reading the written file
//! back. The real ones need `ffmpeg` and `ffprobe` on `PATH`; without
//! them they say so and pass.

use std::collections::BTreeMap;
use std::process::Command;

use denial_markup_kit::doc::{Mark, RedactMode, Shape};
use denial_markup_kit::geom::Rect;
use image::RgbaImage;

use super::*;
use crate::media::decode::frame;
use crate::media::probe::probe;

fn info(frames: Vec<f64>, length: f64) -> Info {
    Info { width: 320, height: 241, frames, length, sound: true, untagged: false, bytes: 400_000 }
}

fn job(info: Info, kept: Span) -> Job {
    Job {
        source: "in.mp4".into(),
        target: "out.mp4".into(),
        info,
        kept,
        sound: true,
        crop: None,
        scene: Scene { marks: Vec::new(), spans: BTreeMap::new(), px_per_lp: 1.0, font: None },
        kind: Kind::Video,
    }
}

fn arrow() -> Mark {
    Mark { id: 1, color: 0, shape: Shape::Arrow { a: [40.0, 200.0], b: [140.0, 200.0], width: 10.0 } }
}

fn redact() -> Mark {
    Mark { id: 2, color: 0, shape: Shape::Redact { rect: Rect::new(180.0, 20.0, 100.0, 60.0), mode: RedactMode::Pixelate, strength: 2 } }
}

fn steady() -> Info {
    info((0..40).map(|n| n as f64 * 0.1).collect(), 4.0)
}

#[test]
fn a_trim_or_the_sound_alone_copies_and_a_mark_or_a_crop_encodes() {
    let mut j = job(steady(), [1.0, 3.0]);
    assert!(!j.encodes() && !j.unchanged());
    j.sound = false;
    assert!(!j.encodes());
    assert!(job(steady(), [0.0, 4.0]).unchanged());
    j.scene.marks.push(arrow());
    assert!(j.encodes());
    let mut cropped = job(steady(), [0.0, 4.0]);
    cropped.crop = Some((0, 0, 100, 100));
    assert!(cropped.encodes() && !cropped.unchanged());
    let mut gif = job(steady(), [0.0, 4.0]);
    gif.kind = Kind::Gif;
    assert!(gif.encodes());
}

#[test]
fn a_copy_names_the_kept_span_and_drops_the_sound_when_off() {
    let mut j = job(steady(), [1.0, 3.0]);
    let args = j.copy_arguments(Path::new("o.partial"));
    let pair = |a: &str, b: &str| args.windows(2).any(|w| w[0] == a && w[1] == b);
    assert!(pair("-ss", "1.000000") && pair("-to", "3.000000") && pair("-c", "copy") && pair("-map", "0:a:0") && pair("-f", "mp4"));
    assert!(args.iter().position(|a| a == "-ss").unwrap() < args.iter().position(|a| a == "-i").unwrap());
    j.sound = false;
    assert!(!j.copy_arguments(Path::new("o")).iter().any(|a| a == "0:a:0"));
    // An untrimmed end is not named.
    assert!(!job(steady(), [1.0, 4.0]).copy_arguments(Path::new("o")).iter().any(|a| a == "-to"));
}

#[test]
fn the_saved_frames_start_at_0_with_the_frame_on_screen_at_the_trim() {
    let j = job(steady(), [1.05, 3.0]);
    assert_eq!(j.frames(), 10..=29);
    let times = j.times();
    assert_eq!(times[0], (10, 0.0));
    assert!((times[1].1 - 0.05).abs() < 1e-9 && times[1].0 == 11);
    assert_eq!(times.len(), 20);
    // H.264 needs an even size.
    assert_eq!(j.region(), (0, 0, 320, 240));
}

#[test]
fn a_held_last_frame_is_written_again_so_the_file_is_as_long_as_the_trim() {
    // The recorder dropped the identical frames from 0.3 to 3.9.
    let j = job(info(vec![0.0, 0.1, 0.2, 0.3, 3.9], 4.0), [0.0, 3.5]);
    let times = j.times();
    assert_eq!(times.iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0, 1, 2, 3, 3, 3]);
    let ends = (times[4].1, times[5].1);
    assert!((ends.0 - 3.3).abs() < 1e-9 && (ends.1 - 3.4).abs() < 1e-9, "{ends:?}");
}

#[test]
fn an_encode_takes_the_sound_of_the_kept_span_from_the_recording() {
    let mut j = job(steady(), [1.0, 3.0]);
    j.scene.marks.push(arrow());
    let args = j.encode_arguments(Path::new("o"));
    let pair = |a: &str, b: &str| args.windows(2).any(|w| w[0] == a && w[1] == b);
    assert!(pair("-f", "matroska") && pair("-ss", "1.000000") && pair("-t", "2.000000") && pair("-map", "1:a:0") && pair("-c:a", "copy"));
    assert!(pair("-c:v", "libx264") && pair("-fps_mode", "passthrough"));
    j.sound = false;
    let silent = j.encode_arguments(Path::new("o"));
    assert!(!silent.iter().any(|a| a == "1:a:0" || a == "in.mp4"));
}

#[test]
fn a_gif_has_12_frames_a_second_and_at_most_720_px() {
    let mut j = job(Info { width: 1216, height: 2688, ..steady() }, [1.0, 3.0]);
    j.kind = Kind::Gif;
    assert_eq!(j.gif_frames().len(), 24);
    assert_eq!(j.gif_frames()[6], (15, 1.5));
    let (scale, size, part) = j.gif_size();
    assert!((scale - 720.0 / 2688.0).abs() < 1e-6);
    assert_eq!(size, (326, 720));
    assert_eq!(part, (0, 0, 325, 720));
    j.info = steady();
    assert_eq!(j.gif_size(), (1.0, (320, 241), (0, 0, 320, 240)));
}

// ---- real saves --------------------------------------------------------------

fn tools() -> bool {
    let has = |tool: &str| Command::new(tool).arg("-version").output().is_ok_and(|out| out.status.success());
    let ok = has("ffmpeg") && has("ffprobe");
    if !ok {
        eprintln!("ffmpeg or ffprobe is not on PATH: the real save is not checked here");
    }
    ok
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("clip-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ffmpeg(args: &[&str]) {
    let out = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).output().unwrap();
    assert!(out.status.success(), "ffmpeg {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn ffprobe(args: &[&str], path: &Path) -> String {
    let out = Command::new("ffprobe").args(["-v", "error"]).args(args).arg(path).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A 4 s, 30 fps recording with a tone: moving colour bars, a keyframe each
/// half second. `dropped`: the frames from 0.67 to 2.37 s are left out, as
/// a recorder leaves out frames in which nothing moved.
fn recording(dir: &Path, dropped: bool) -> PathBuf {
    let path = dir.join("Recording-20261217-120000.mp4");
    let filter = if dropped { "select='not(between(n,20,70))'" } else { "null" };
    ffmpeg(&[
        "-f", "lavfi", "-i", "testsrc2=size=320x240:rate=30", "-f", "lavfi", "-i", "sine=frequency=440",
        "-t", "4", "-vf", filter, "-fps_mode", "vfr", "-c:v", "libx264", "-preset", "veryfast", "-bf", "0", "-g", "15", "-pix_fmt", "yuv420p", "-c:a", "aac",
        path.to_str().unwrap(),
    ]);
    path
}

fn real_job(source: &Path, target: PathBuf) -> Job {
    let info = probe(source).unwrap();
    let length = info.length;
    Job { source: source.into(), target, kept: [0.0, length], ..job(info, [0.0, 0.0]) }
}

/// How much two pictures differ over `r`: the mean of the channels' gaps.
fn gap(a: &RgbaImage, b: &RgbaImage, r: (u32, u32, u32, u32)) -> f64 {
    let mut sum = 0u64;
    for y in r.1..r.1 + r.3 {
        for x in r.0..r.0 + r.2 {
            let (p, q) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            sum += (0..3).map(|c| (p[c] as i64 - q[c] as i64).unsigned_abs()).sum::<u64>();
        }
    }
    sum as f64 / (r.2 * r.3 * 3) as f64
}

const ARROW: (u32, u32, u32, u32) = (60, 197, 50, 6);
const REDACTED: (u32, u32, u32, u32) = (190, 30, 80, 40);
const CLEAR: (u32, u32, u32, u32) = (20, 100, 60, 40);

#[test]
fn a_trim_alone_is_a_copy_of_the_recording_s_own_packets() {
    if !tools() {
        return;
    }
    let dir = scratch("copy");
    let source = recording(&dir, false);
    let mut j = real_job(&source, dir.join("out.mp4"));
    j.kept = [1.0, 3.0];
    assert!(!j.encodes());
    j.run(&Progress::default()).unwrap();
    let out = probe(&j.target).unwrap();
    assert!((out.length - 2.0).abs() < 0.05, "length {}", out.length);
    assert!(out.sound);
    // The same packets, byte for byte: their sizes in order are a run of
    // the recording's own.
    let sizes = |path: &Path| ffprobe(&["-select_streams", "v:0", "-show_entries", "packet=size", "-of", "csv=p=0"], path);
    let (all, kept) = (sizes(&source), sizes(&j.target));
    assert!(kept.lines().count() >= 60 && all.contains(kept.trim()), "the output's packets are the source's");
    assert!(!dir.join("out.mp4.partial").exists());
    // Sound off drops the track and still copies.
    j.sound = false;
    j.target = dir.join("silent.mp4");
    j.run(&Progress::default()).unwrap();
    assert!(!probe(&j.target).unwrap().sound);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_save_burns_a_timed_arrow_and_a_whole_clip_redaction_into_the_trimmed_frames() {
    if !tools() {
        return;
    }
    let dir = scratch("encode");
    let source = recording(&dir, false);
    let mut j = real_job(&source, dir.join("out.mp4"));
    j.kept = [0.5, 3.5];
    j.scene.marks = vec![redact(), arrow()];
    j.scene.spans.insert(1, [1.5, 2.5]);
    let progress = Progress::default();
    j.run(&progress).unwrap();
    assert_eq!(progress.share(), 1.0);
    let out = probe(&j.target).unwrap();
    assert!((out.length - 3.0).abs() < 0.05, "length {}", out.length);
    assert_eq!((out.width, out.height, out.sound, out.frames.len()), (320, 240, true, 90));
    let codec = ffprobe(&["-select_streams", "v:0", "-show_entries", "stream=codec_name,pix_fmt", "-of", "csv=p=0"], &j.target);
    assert_eq!(codec.trim(), "h264,yuv420p");
    let size = (320, 240);
    for (index, t) in out.frames.iter().enumerate().step_by(3) {
        let saved = frame(&j.target, &out, index, size).unwrap();
        let original = frame(&source, &j.info, j.info.frame_at(t + 0.5), size).unwrap();
        let clip_time = t + 0.5;
        assert!(gap(&saved, &original, CLEAR) < 6.0, "frame {index}: untouched pixels stay");
        assert!(gap(&saved, &original, REDACTED) > 12.0, "frame {index}: redacted");
        let arrow_gap = gap(&saved, &original, ARROW);
        if (1.62..2.38).contains(&clip_time) {
            assert!(arrow_gap > 40.0, "frame {index} at {clip_time:.2}: the arrow shows ({arrow_gap:.1})");
        } else if !(1.5..2.5).contains(&clip_time) {
            assert!(arrow_gap < 8.0, "frame {index} at {clip_time:.2}: no arrow ({arrow_gap:.1})");
        }
    }
    // Sound off: no track.
    j.sound = false;
    j.target = dir.join("silent.mp4");
    j.run(&Progress::default()).unwrap();
    assert!(!probe(&j.target).unwrap().sound);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_recording_with_dropped_frames_keeps_each_frame_s_time_through_a_save() {
    if !tools() {
        return;
    }
    let dir = scratch("vfr");
    let source = recording(&dir, true);
    let mut j = real_job(&source, dir.join("out.mp4"));
    assert!(j.info.frames.len() < 100, "frames were dropped: {}", j.info.frames.len());
    let hole = j.info.frames.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    assert!(hole > 1.5, "a hole of {hole:.2} s");
    j.scene.marks = vec![arrow()];
    j.run(&Progress::default()).unwrap();
    let out = probe(&j.target).unwrap();
    assert_eq!(out.frames.len(), j.info.frames.len());
    for (saved, original) in out.frames.iter().zip(&j.info.frames) {
        assert!((saved - original).abs() < 0.002, "{saved} for {original}");
    }
    assert!((out.length - j.info.length).abs() < 0.05);
    // A trim that ends inside the hole: the held frame lasts to the end.
    j.kept = [0.2, 1.8];
    j.target = dir.join("held.mp4");
    j.run(&Progress::default()).unwrap();
    let held = probe(&j.target).unwrap();
    assert!((held.length - 1.6).abs() < 0.05, "length {} frames {:?} {}", held.length, &held.frames[held.frames.len() - 4..], ffprobe(&["-show_entries", "stream=codec_type,duration,start_time,nb_frames:format=duration", "-of", "compact"], &j.target));
    // And a copy keeps the times too.
    j.scene.marks.clear();
    j.kept = [0.0, j.info.length];
    j.sound = false;
    j.target = dir.join("copy.mp4");
    j.run(&Progress::default()).unwrap();
    assert_eq!(probe(&j.target).unwrap().frames.len(), j.info.frames.len());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_gif_holds_the_marks_at_12_frames_a_second_and_a_cancelled_save_writes_nothing() {
    if !tools() {
        return;
    }
    let dir = scratch("gif");
    let source = recording(&dir, false);
    let mut j = real_job(&source, dir.join("Recording-20261217-120000.gif"));
    j.kind = Kind::Gif;
    j.kept = [1.0, 3.0];
    j.scene.marks = vec![redact(), arrow()];
    j.scene.spans.insert(1, [1.5, 2.5]);
    j.run(&Progress::default()).unwrap();
    let said = ffprobe(&["-count_frames", "-show_entries", "stream=codec_name,width,height,nb_read_frames", "-of", "csv=p=0"], &j.target);
    assert_eq!(said.trim(), "gif,320,240,24");
    let gif = probe(&j.target).unwrap();
    let size = (320, 240);
    for (index, t) in gif.frames.iter().enumerate() {
        let saved = frame(&j.target, &gif, index, size).unwrap();
        let clip_time = 1.0 + t;
        let original = frame(&source, &j.info, j.info.frame_at(clip_time), size).unwrap();
        assert!(gap(&saved, &original, REDACTED) > 12.0, "frame {index}: redacted");
        let arrow_gap = gap(&saved, &original, ARROW);
        if (1.62..2.38).contains(&clip_time) {
            assert!(arrow_gap > 40.0, "frame {index} at {clip_time:.2}: the arrow shows ({arrow_gap:.1})");
        } else if !(1.5..2.5).contains(&clip_time) {
            assert!(arrow_gap < 25.0, "frame {index} at {clip_time:.2}: no arrow ({arrow_gap:.1})");
        }
    }
    // Cancelled before it starts: nothing is left behind.
    j.target = dir.join("cancelled.gif");
    let progress = Progress::default();
    progress.cancel.store(true, Ordering::Relaxed);
    assert_eq!(j.run(&progress), Err(Failure::Cancelled));
    assert!(!j.target.exists() && !partial(&j.target).exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// The recorder's files: an ordinary MP4 when it ended properly
/// (`hybrid_fragmented`), a fragmented one when it was killed; and
/// upstream's plain recorder's, with no sound and a name of its own.
fn recorder_file(dir: &Path, name: &str, movflags: &str, sound: bool) -> PathBuf {
    let path = dir.join(name);
    let mut args = vec!["-f", "lavfi", "-i", "testsrc2=size=320x240:rate=60"];
    if sound {
        args.extend(["-f", "lavfi", "-i", "sine=frequency=440", "-c:a", "aac"]);
    }
    args.extend(["-t", "4", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "20", "-g", "60", "-pix_fmt", "yuv420p", "-movflags", movflags]);
    args.push(path.to_str().unwrap());
    ffmpeg(&args);
    path
}

/// Opens, reads a late frame of, trims by copy and saves with a mark.
fn open_scrub_trim_export(source: &Path, sound: bool) {
    let dir = source.parent().unwrap().to_path_buf();
    let stem = source.file_stem().unwrap().to_string_lossy().into_owned();
    let mut j = real_job(source, dir.join(format!("{stem}-copy.mp4")));
    assert_eq!((j.info.frames.len(), j.info.sound), (240, sound), "{stem}: opened");
    assert!((j.info.length - 4.0).abs() < 0.05, "{stem}: length {}", j.info.length);
    // Scrub: a frame near the end is that frame, not an earlier one.
    let late = frame(source, &j.info, 200, (320, 240)).unwrap();
    let mut run = Frames::open(source, &j.info, 0, None, (320, 240)).unwrap();
    for _ in 0..200 {
        assert!(run.skip());
    }
    let same = run.next().unwrap();
    assert!(gap(&late, &same, (0, 0, 320, 240)) < 0.01, "{stem}: frame 200 by seek is frame 200 by reading");
    j.kept = [1.0, 3.0];
    j.run(&Progress::default()).unwrap();
    let copy = probe(&j.target).unwrap();
    assert!((copy.length - 2.0).abs() < 0.05 && copy.sound == sound, "{stem}: copy {} s", copy.length);
    j.scene.marks = vec![arrow()];
    j.target = dir.join(format!("{stem}-edited.mp4"));
    j.run(&Progress::default()).unwrap();
    let out = probe(&j.target).unwrap();
    assert!((120..=121).contains(&out.frames.len()) && out.sound == sound, "{stem}: encoded {} frames", out.frames.len());
    assert!((out.length - 2.0).abs() < 0.05, "{stem}: encoded {} s", out.length);
    let saved = frame(&j.target, &out, 60, (320, 240)).unwrap();
    let original = frame(source, &j.info, j.info.frame_at(1.0 + out.frames[60] + 0.001), (320, 240)).unwrap();
    assert!(gap(&saved, &original, ARROW) > 40.0 && gap(&saved, &original, CLEAR) < 6.0, "{stem}: the arrow on the right frame");
}

#[test]
fn a_recording_that_ended_properly_opens_scrubs_trims_and_saves() {
    if !tools() {
        return;
    }
    let dir = scratch("hybrid");
    open_scrub_trim_export(&recorder_file(&dir, "Recording-20261217-120000.mp4", "+hybrid_fragmented", true), true);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_recording_left_fragmented_by_a_killed_recorder_opens_scrubs_trims_and_saves() {
    if !tools() {
        return;
    }
    let dir = scratch("fragmented");
    let source = recorder_file(&dir, "Recording-20261217-120001.mp4", "+frag_keyframe+empty_moov+default_base_moof", true);
    let said = ffprobe(&["-show_entries", "format_tags=compatible_brands", "-of", "csv=p=0"], &source);
    assert!(!ffprobe(&["-show_entries", "stream=nb_frames", "-select_streams", "v:0", "-of", "csv=p=0"], &source).trim().starts_with("240"), "fragmented: no frame count in its header ({said})");
    open_scrub_trim_export(&source, true);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn upstream_s_recorder_file_with_no_sound_and_its_own_name_opens_and_saves() {
    if !tools() {
        return;
    }
    let dir = scratch("upstream");
    open_scrub_trim_export(&recorder_file(&dir, "Screen recording 2026-12-17 12-00-00.mp4", "+faststart", false), false);
    let _ = std::fs::remove_dir_all(dir);
}

/// Not a check: how long the saves of a real recording take here. Run it
/// in a release build with `CLIP_BENCH_SAMPLE=<mp4> cargo test --release
/// -p clip -- --ignored --nocapture times`.
#[test]
#[ignore = "a measurement; needs CLIP_BENCH_SAMPLE"]
fn times_of_the_saves_of_a_real_recording() {
    let Some(sample) = std::env::var_os("CLIP_BENCH_SAMPLE").map(PathBuf::from) else {
        return;
    };
    let dir = scratch("bench");
    let mut j = real_job(&sample, dir.join("out.mp4"));
    let (w, h) = (j.info.width as f32, j.info.height as f32);
    let timed = |j: &Job, what: &str| {
        let start = std::time::Instant::now();
        j.run(&Progress::default()).unwrap();
        let bytes = std::fs::metadata(&j.target).map_or(0, |meta| meta.len());
        println!("{what}: {:.2} s, {bytes} bytes", start.elapsed().as_secs_f64());
    };
    println!("{}x{}, {:.1} s, {} frames", j.info.width, j.info.height, j.info.length, j.info.frames.len());
    j.kept = [2.0, 9.0];
    timed(&j, "trim alone (copy), 7 s kept");
    j.kept = [0.0, j.info.length];
    j.scene.px_per_lp = 2.0;
    j.scene.marks = vec![
        Mark { id: 1, color: 0, shape: Shape::Arrow { a: [0.27 * w, 0.58 * h], b: [0.58 * w, 0.44 * h], width: 8.0 } },
        Mark { id: 2, color: 0, shape: Shape::Redact { rect: Rect::new(0.06 * w, 0.23 * h, 0.46 * w, 0.05 * h), mode: RedactMode::Pixelate, strength: 1 } },
    ];
    j.scene.spans.insert(1, [3.0, 6.0]);
    timed(&j, "video with a timed arrow and a redaction, whole clip");
    j.kind = Kind::Gif;
    j.target = dir.join("out.gif");
    timed(&j, "GIF with the same marks, whole clip");
    let _ = std::fs::remove_dir_all(dir);
}
