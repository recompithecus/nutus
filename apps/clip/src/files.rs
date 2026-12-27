//! Files: where a save goes, the recordings folder, a recording's
//! thumbnail, and the clipboard, which takes a saved clip as a file.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use denial_markup_kit::clipboard::find;
use image::RgbaImage;

/// Where Done saves an edit of `source`. A fresh MP4, a recording the user
/// has not seen saved, is written over; any other file gets the first free
/// `-edited` sibling.
pub fn video_target(source: &Path, fresh: bool, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let mp4 = source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
    if fresh && mp4 {
        return source.to_path_buf();
    }
    let stem = source.file_stem().map_or_else(|| "recording".into(), |stem| stem.to_string_lossy().into_owned());
    let dir = source.parent().unwrap_or(Path::new(""));
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{stem}-edited.mp4") } else { format!("{stem}-edited-{n}.mp4") }))
        .find(|path| !exists(path))
        .expect("an unused name")
}

/// Share's GIF: `<stem>.gif` beside the video.
pub fn gif_target(source: &Path) -> PathBuf {
    source.with_extension("gif")
}

/// `$XDG_VIDEOS_DIR/Screen recordings`, else `~/Videos/Screen recordings`.
pub fn recordings_dir() -> Option<PathBuf> {
    recordings_dir_from(std::env::var_os("XDG_VIDEOS_DIR").map(PathBuf::from), std::env::var_os("HOME").map(PathBuf::from))
}

pub fn recordings_dir_from(videos: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    videos.filter(|dir| dir.is_absolute()).or_else(|| home.map(|home| home.join("Videos"))).map(|videos| videos.join("Screen recordings"))
}

/// A recording, by its name: any MP4, whoever named it.
pub fn is_recording(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
}

/// A recording's first frame, its longer side about `side` px, and its
/// length as the tile says it.
pub fn thumbnail(path: &Path, side: u32) -> Option<(RgbaImage, Option<String>)> {
    let info = crate::media::probe::probe(path).ok()?;
    let scale = (side as f32 / info.width.max(info.height) as f32).min(1.0);
    let size = crate::media::decode::scaled_size(&info, scale);
    let frame = crate::media::decode::frame(path, &info, 0, size).ok()?;
    Some((frame, Some(crate::timeline::clock(info.length))))
}

/// A file as the clipboard holds it: its URI and a line end.
pub fn uri_list(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut uri = String::from("file://");
    for byte in absolute.as_os_str().as_encoded_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' => uri.push(*byte as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri.push_str("\r\n");
    uri
}

/// Puts the file at `path` on the clipboard as `text/uri-list`, through
/// `wl-copy`, which keeps offering it after Clip has closed.
pub fn copy_file(path: &Path) -> Result<(), String> {
    let search = std::env::var_os("PATH").ok_or("PATH is not set")?;
    let program = find(&search.to_string_lossy(), "wl-copy", |candidate| candidate.is_file()).ok_or("wl-copy is not installed")?;
    let mut child = Command::new(&program)
        .args(["--type", "text/uri-list"])
        .stdin(Stdio::piped())
        // No pipes but stdin: wl-copy's fork inherits them and lives on.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    let written = child.stdin.take().map(|mut stdin| stdin.write_all(uri_list(path).as_bytes()));
    let status = child.wait().map_err(|error| error.to_string())?;
    if let Some(Err(error)) = written {
        return Err(error.to_string());
    }
    if !status.success() {
        return Err(format!("{} failed ({status})", program.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn done_writes_over_a_fresh_recording_and_beside_any_other() {
        let source = Path::new("/v/Screen recordings/Recording-20261217-120000.mp4");
        assert_eq!(video_target(source, true, |_| true), source);
        assert_eq!(video_target(source, false, |_| false), Path::new("/v/Screen recordings/Recording-20261217-120000-edited.mp4"));
        let taken = |path: &Path| path.ends_with("Recording-20261217-120000-edited.mp4");
        assert_eq!(video_target(source, false, taken), Path::new("/v/Screen recordings/Recording-20261217-120000-edited-2.mp4"));
        // A fresh file that is not an MP4 is never written over as one.
        assert_eq!(video_target(Path::new("/v/a.mkv"), true, |_| false), Path::new("/v/a-edited.mp4"));
    }

    #[test]
    fn the_gif_sits_beside_the_video_under_its_name() {
        assert_eq!(gif_target(Path::new("/v/Recording-20261217-120000.mp4")), Path::new("/v/Recording-20261217-120000.gif"));
    }

    #[test]
    fn the_recordings_folder_is_under_the_videos_folder() {
        assert_eq!(recordings_dir_from(Some("/data/Videos".into()), Some("/home/u".into())), Some("/data/Videos/Screen recordings".into()));
        assert_eq!(recordings_dir_from(None, Some("/home/u".into())), Some("/home/u/Videos/Screen recordings".into()));
        assert_eq!(recordings_dir_from(Some("relative".into()), Some("/home/u".into())), Some("/home/u/Videos/Screen recordings".into()));
        assert!(is_recording(Path::new("Screen recording 2026-12-17.MP4")) && !is_recording(Path::new("a.gif")));
    }

    #[test]
    fn a_file_goes_to_the_clipboard_as_its_uri() {
        assert_eq!(uri_list(Path::new("/v/Screen recordings/Recording-1.mp4")), "file:///v/Screen%20recordings/Recording-1.mp4\r\n");
    }
}
