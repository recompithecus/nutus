//! Frames of a recording as RGBA pixels, from an `ffmpeg` process: one
//! frame for where the playhead rests, or a run of frames for playback and
//! for a save. A run is read lazily: the pipe holds `ffmpeg` back until the
//! next frame is asked for.

use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use image::RgbaImage;

use super::probe::Info;

/// Why a tool could not be started or what it said when it failed.
pub fn spawn_error(tool: &str, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound { format!("{tool} is not installed") } else { format!("{tool}: {error}") }
}

/// Asks for a 1 MiB pipe in place of the usual 64 KiB: a frame is many
/// megabytes, and fewer, larger writes move it faster. A refusal changes
/// nothing.
pub fn widen_pipe(pipe: &impl std::os::fd::AsRawFd) {
    // SAFETY: fcntl on a descriptor this process owns; the result is not needed.
    unsafe {
        libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20);
    }
}

/// The size frames are decoded at when shown `scale` of their own size:
/// whole, even pixels.
pub fn scaled_size(info: &Info, scale: f32) -> (u32, u32) {
    let even = |n: u32| (((n as f32 * scale).round() as u32).max(2) / 2) * 2;
    if scale >= 1.0 { (info.width, info.height) } else { (even(info.width), even(info.height)) }
}

/// The arguments that make `ffmpeg` write frames from frame `from` on, at
/// `size`, as raw RGBA, each frame once whatever its time.
pub fn arguments(path: &Path, info: &Info, from: usize, count: Option<usize>, size: (u32, u32)) -> Vec<String> {
    let mut args: Vec<String> = ["-v", "error", "-nostdin"].map(String::from).to_vec();
    if let Some(at) = info.seek_before(from) {
        args.extend(["-ss".into(), format!("{at:.6}")]);
    }
    args.extend(["-i".into(), path.to_string_lossy().into_owned(), "-map".into(), "0:v:0".into()]);
    if let Some(count) = count {
        args.extend(["-frames:v".into(), count.to_string()]);
    }
    let matrix = if info.untagged { ":in_color_matrix=bt709" } else { "" };
    {
        args.extend(["-vf".into(), format!("scale={}:{}:flags=bilinear+accurate_rnd+full_chroma_int{matrix}", size.0, size.1)]);
    }
    args.extend(["-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgba", "-"].map(String::from));
    args
}

/// A run of frames from one `ffmpeg`.
pub struct Frames {
    child: Child,
    out: ChildStdout,
    size: (u32, u32),
    /// The index of the frame `next` gives.
    pub at: usize,
}

impl Frames {
    /// Frames of `path` from frame `from` on, `count` of them or to the end.
    pub fn open(path: &Path, info: &Info, from: usize, count: Option<usize>, size: (u32, u32)) -> Result<Self, String> {
        let mut child = Command::new("ffmpeg")
            .args(arguments(path, info, from, count, size))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| spawn_error("ffmpeg", &error))?;
        let out = child.stdout.take().ok_or("ffmpeg gave no output")?;
        widen_pipe(&out);
        Ok(Self { child, out, size, at: from })
    }

    /// The next frame, or none at the end.
    pub fn next(&mut self) -> Option<RgbaImage> {
        let mut pixels = vec![0u8; self.size.0 as usize * self.size.1 as usize * 4];
        self.out.read_exact(&mut pixels).ok()?;
        self.at += 1;
        RgbaImage::from_raw(self.size.0, self.size.1, pixels)
    }

    /// Reads past the next frame without keeping it.
    #[cfg(test)]
    pub fn skip(&mut self) -> bool {
        self.next().is_some()
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Frame `index` of `path` at `size`.
pub fn frame(path: &Path, info: &Info, index: usize, size: (u32, u32)) -> Result<RgbaImage, String> {
    Frames::open(path, info, index, Some(1), size)?.next().ok_or_else(|| "The frame could not be read".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> Info {
        Info { width: 1216, height: 2688, frames: vec![0.0, 0.1, 0.8], length: 0.9, sound: true, untagged: false, bytes: 0 }
    }

    #[test]
    fn a_seek_lands_between_the_frame_and_the_one_before() {
        let args = arguments(Path::new("a.mp4"), &info(), 2, Some(1), (1216, 2688));
        let at = args.iter().position(|arg| arg == "-ss").expect("a seek");
        assert_eq!(args[at + 1], "0.450000");
        assert!(at < args.iter().position(|arg| arg == "-i").unwrap(), "the seek is the input's");
                // The first frame needs no seek.
        assert!(!arguments(Path::new("a.mp4"), &info(), 0, None, (1216, 2688)).iter().any(|arg| arg == "-ss"));
    }

    #[test]
    fn frames_keep_their_own_times_and_a_smaller_size_is_even() {
        let size = scaled_size(&info(), 0.333);
        assert_eq!(size, (404, 894));
        assert_eq!(scaled_size(&info(), 1.0), (1216, 2688));
        let args = arguments(Path::new("a.mp4"), &info(), 0, None, size);
        assert!(args.windows(2).any(|pair| pair == ["-fps_mode", "passthrough"]));
        assert!(args.contains(&"scale=404:894:flags=bilinear+accurate_rnd+full_chroma_int".to_owned()));
        // A file that does not name its colours is read as BT.709.
        let untagged = Info { untagged: true, ..info() };
        assert!(arguments(Path::new("a.mp4"), &untagged, 0, None, (1216, 2688)).contains(&"scale=1216:2688:flags=bilinear+accurate_rnd+full_chroma_int:in_color_matrix=bt709".to_owned()));
    }
}
