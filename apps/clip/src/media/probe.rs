//! What a recording is: its picture's size, every frame's time, and
//! whether it has sound. Read with `ffprobe`. A screen recorder may drop
//! identical frames, so the frames' own times are the timeline: nothing
//! here assumes a constant rate.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

/// A recording as Clip sees it. Times are seconds from the file's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    /// The picture as shown, after any rotation the file asks for.
    pub width: u32,
    pub height: u32,
    /// Each frame's time, ascending.
    pub frames: Vec<f64>,
    /// Where the last frame ends.
    pub length: f64,
    pub sound: bool,
    /// The file's size, for the Share sheet's estimate.
    pub bytes: u64,
}

impl Info {
    /// The frame on screen at `t`: the last one at or before it.
    pub fn frame_at(&self, t: f64) -> usize {
        self.frames.partition_point(|at| *at <= t + 1e-9).saturating_sub(1)
    }

    /// The first frame at or after `t`.
    pub fn frame_from(&self, t: f64) -> usize {
        self.frames.partition_point(|at| *at < t - 1e-9).min(self.frames.len().saturating_sub(1))
    }

    /// When frame `index` ends: the next frame's time, or the length.
    pub fn frame_end(&self, index: usize) -> f64 {
        self.frames.get(index + 1).copied().unwrap_or(self.length)
    }

    /// A time between frame `index` and the one before it: seeking there
    /// lands on `index` whatever the rounding. None for the first frame.
    pub fn seek_before(&self, index: usize) -> Option<f64> {
        (index > 0).then(|| (self.frames[index - 1] + self.frames[index]) / 2.0)
    }
}

#[derive(Deserialize)]
struct Probe {
    #[serde(default)]
    streams: Vec<Stream>,
    format: Option<Format>,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<String>,
    #[serde(default)]
    side_data_list: Vec<SideData>,
}

#[derive(Deserialize)]
struct SideData {
    rotation: Option<f64>,
}

#[derive(Deserialize)]
struct Format {
    start_time: Option<String>,
    duration: Option<String>,
    size: Option<String>,
}

fn number(text: &Option<String>) -> Option<f64> {
    text.as_deref().and_then(|text| text.parse().ok())
}

/// The frames' times from `ffprobe`'s packet list (`pts_time,duration_time`
/// a line), ascending, from the file's start at `start`; and where the
/// last frame ends, when the packets say how long they last.
pub fn frame_times(packets: &str, start: f64) -> (Vec<f64>, Option<f64>) {
    let mut end: Option<f64> = None;
    let mut times = Vec::new();
    for line in packets.lines() {
        let mut fields = line.split(',').map(|field| field.trim().parse::<f64>().ok());
        let Some(Some(at)) = fields.next() else {
            continue;
        };
        let at = (at - start).max(0.0);
        if let Some(Some(lasts)) = fields.next() {
            end = Some(end.map_or(at + lasts, |end| end.max(at + lasts)));
        }
        times.push(at);
    }
    times.sort_by(f64::total_cmp);
    times.dedup();
    (times, end)
}

/// The recording `streams` (ffprobe's JSON) and `packets` describe.
pub fn info(streams: &str, packets: &str) -> Result<Info, String> {
    let probe: Probe = serde_json::from_str(streams).map_err(|error| format!("ffprobe's answer was not understood: {error}"))?;
    let is = |stream: &&Stream, kind: &str| stream.codec_type.as_deref() == Some(kind);
    let video = probe.streams.iter().find(|stream| is(stream, "video")).ok_or("It has no picture")?;
    let (Some(mut width), Some(mut height)) = (video.width, video.height) else {
        return Err("Its picture has no size".into());
    };
    let quarter_turn = video.side_data_list.iter().filter_map(|data| data.rotation).any(|turn| (turn.abs() - 90.0).abs() < 1.0 || (turn.abs() - 270.0).abs() < 1.0);
    if quarter_turn {
        std::mem::swap(&mut width, &mut height);
    }
    let format = probe.format.as_ref();
    let start = format.and_then(|format| number(&format.start_time)).unwrap_or(0.0);
    let (frames, end) = frame_times(packets, start);
    let (Some(&first), Some(&last)) = (frames.first(), frames.last()) else {
        return Err("It has no frames".into());
    };
    // The last frame lasts as long as its packet says; else as the stream
    // says; else as long as a usual frame of this recording. A track's
    // stated length alone is not trusted: with reordered frames and long
    // holds it can be far short of the last frame.
    let usual = if frames.len() > 1 { ((last - first) / (frames.len() - 1) as f64).min(0.1) } else { 1.0 / 30.0 };
    let stated = number(&video.duration);
    let length = end.or(stated).filter(|length| *length > last && *length <= last + 1.0).unwrap_or(last + usual);
    Ok(Info {
        width,
        height,
        frames,
        length,
        sound: probe.streams.iter().any(|stream| is(&stream, "audio")),
        bytes: format.and_then(|format| number(&format.size)).unwrap_or(0.0) as u64,
    })
}

fn run(args: &[&str], path: &Path) -> Result<String, String> {
    let output = Command::new("ffprobe")
        .args(["-v", "error"])
        .args(args)
        .arg(path)
        .output()
        .map_err(|error| if error.kind() == std::io::ErrorKind::NotFound { "ffprobe is not installed".to_owned() } else { error.to_string() })?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(said.lines().last().unwrap_or("ffprobe failed").trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads the recording at `path`.
pub fn probe(path: &Path) -> Result<Info, String> {
    let streams = run(&["-of", "json", "-show_streams", "-show_format"], path)?;
    let packets = run(&["-select_streams", "v:0", "-show_entries", "packet=pts_time,duration_time", "-of", "csv=p=0"], path)?;
    info(&streams, &packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STREAMS: &str = r#"{"streams":[{"codec_type":"video","width":1216,"height":2688,"duration":"1.000000"},{"codec_type":"audio"}],"format":{"start_time":"0.000000","duration":"1.000000","size":"1500000"}}"#;

    #[test]
    fn frames_come_in_time_order_whatever_the_packet_order() {
        // B-frames: packets are in decode order.
        let (times, end) = frame_times("0.000000,0.033333\n0.133333,0.033333\n0.066667,0.033333\n0.033333,0.033333\nN/A,N/A\n", 0.0);
        assert_eq!(times, [0.0, 0.033333, 0.066667, 0.133333]);
        assert!((end.unwrap() - 0.166666).abs() < 1e-9);
    }

    #[test]
    fn a_recording_with_dropped_frames_keeps_each_frame_s_own_time() {
        // Nothing moved between 0.1 and 0.8: the recorder wrote no frames.
        let info = info(STREAMS, "0.0\n0.05\n0.1\n0.8\n0.85\n").unwrap();
        assert_eq!(info.frames.len(), 5);
        assert_eq!(info.frame_at(0.5), 2);
        assert_eq!(info.frame_at(0.8), 3);
        assert_eq!(info.frame_at(0.79), 2);
        assert_eq!(info.frame_from(0.5), 3);
        assert_eq!(info.frame_end(2), 0.8);
        assert_eq!(info.frame_end(4), 1.0);
        assert_eq!(info.seek_before(3), Some(0.45));
        assert_eq!(info.seek_before(0), None);
        assert!(info.sound);
        assert_eq!((info.width, info.height, info.bytes), (1216, 2688, 1_500_000));
    }

    #[test]
    fn a_file_with_no_sound_and_a_late_start_reads_from_its_own_start() {
        let streams = r#"{"streams":[{"codec_type":"video","width":1080,"height":2388}],"format":{"start_time":"0.040000","duration":"0.200000"}}"#;
        let info = info(streams, "0.04,0.1\n0.14,0.1\n").unwrap();
        assert!(!info.sound);
        assert_eq!(info.frames, [0.0, 0.1]);
        assert!((info.length - 0.2).abs() < 1e-9);
    }

    #[test]
    fn a_track_that_states_a_short_length_ends_where_its_last_frame_does() {
        // Reordered frames with a long hold: the track says 0.53 s.
        let streams = r#"{"streams":[{"codec_type":"video","width":320,"height":240,"duration":"0.533333"}],"format":{"duration":"1.611995"}}"#;
        let info = info(streams, "0.4,0.033333\n1.566667,0.033333\n0.433333,0.033333\n1.533333,0.033333\n").unwrap();
        assert!((info.length - 1.6).abs() < 1e-6);
    }

    #[test]
    fn a_quarter_turn_swaps_the_size() {
        let streams = r#"{"streams":[{"codec_type":"video","width":1920,"height":1080,"side_data_list":[{"rotation":-90}]}],"format":{}}"#;
        let info = info(streams, "0.0\n").unwrap();
        assert_eq!((info.width, info.height), (1080, 1920));
    }

    #[test]
    fn a_file_with_no_picture_says_so() {
        assert_eq!(info(r#"{"streams":[{"codec_type":"audio"}]}"#, ""), Err("It has no picture".into()));
        assert_eq!(info(STREAMS, ""), Err("It has no frames".into()));
    }
}
