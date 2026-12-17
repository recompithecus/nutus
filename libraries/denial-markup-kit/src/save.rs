//! Where the edit goes and how: a fresh capture is overwritten, any other
//! file gets a sibling `<stem>-edited.png` (then `-edited-2`, …). The PNG is
//! written to `<name>.png.partial` and renamed, so a reader never sees half
//! a file. On Done the shell reads what happened from stdout.

use std::io::Write;
use std::path::{Path, PathBuf};

use image::RgbaImage;

/// Where to save an edit of `source`. A fresh PNG is overwritten; anything
/// else, a fresh JPEG included, gets the first free `-edited` sibling.
pub fn target(source: &Path, fresh: bool, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let png = source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if fresh && png {
        return source.to_path_buf();
    }
    let stem = source.file_stem().map_or_else(|| "screenshot".into(), |stem| stem.to_string_lossy().into_owned());
    let dir = source.parent().unwrap_or(Path::new(""));
    (1..)
        .map(|n| {
            let name = if n == 1 { format!("{stem}-edited.png") } else { format!("{stem}-edited-{n}.png") };
            dir.join(name)
        })
        .find(|path| !exists(path))
        .expect("an unused name")
}

/// `path` with `.partial` after its name.
pub fn partial(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".partial");
    path.with_file_name(name)
}

/// Encodes `image` as PNG into `path`'s partial file, then renames it over
/// `path`. The partial file is removed if anything fails.
pub fn write_png(path: &Path, image: &RgbaImage) -> std::io::Result<()> {
    let partial = partial(path);
    let result = (|| {
        let mut file = std::io::BufWriter::new(std::fs::File::create(&partial)?);
        image.write_to(&mut file, image::ImageFormat::Png).map_err(std::io::Error::other)?;
        let file = file.into_inner().map_err(|error| error.into_error())?;
        file.sync_all()?;
        std::fs::rename(&partial, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

/// Encodes `image` as PNG in memory, for the clipboard.
pub fn png_bytes(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// What Markup prints on Done: `saved <absolute path>`, then `redacted`
/// when the result holds a redaction. Nothing when nothing was saved.
pub fn report(saved: Option<&Path>, redacted: bool) -> String {
    let Some(path) = saved else {
        return String::new();
    };
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = format!("saved {}\n", absolute.display());
    if redacted {
        out.push_str("redacted\n");
    }
    out
}

/// Prints the report and flushes it, before the window closes.
pub fn print_report(saved: Option<&Path>, redacted: bool) {
    let report = report(saved, redacted);
    if !report.is_empty() {
        let mut stdout = std::io::stdout().lock();
        let _ = stdout.write_all(report.as_bytes());
        let _ = stdout.flush();
    }
}

/// A save's failure in a few words, for the chip "Could not save. {reason}".
pub fn reason(error: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match error.kind() {
        PermissionDenied | ReadOnlyFilesystem => "The folder is read-only.".into(),
        StorageFull => "The disk is full.".into(),
        NotFound => "The folder is gone.".into(),
        _ => match error.raw_os_error() {
            Some(libc::ENOSPC) => "The disk is full.".into(),
            _ => format!("{error}."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_capture_is_overwritten() {
        let source = Path::new("/home/s/Pictures/Screenshots/2026-12-16.png");
        assert_eq!(target(source, true, |_| true), source);
    }

    #[test]
    fn any_other_file_gets_the_first_free_edited_sibling() {
        let source = Path::new("/p/shot.png");
        assert_eq!(target(source, false, |_| false), Path::new("/p/shot-edited.png"));
        let taken = |path: &Path| path == Path::new("/p/shot-edited.png") || path == Path::new("/p/shot-edited-2.png");
        assert_eq!(target(source, false, taken), Path::new("/p/shot-edited-3.png"));
        // A fresh JPEG is not overwritten with PNG bytes.
        assert_eq!(target(Path::new("/p/a.JPG"), true, |_| false), Path::new("/p/a-edited.png"));
    }

    #[test]
    fn the_report_is_one_line_and_redacted_on_a_second() {
        assert_eq!(report(None, true), "");
        assert_eq!(report(Some(Path::new("/p/shot.png")), false), "saved /p/shot.png\n");
        assert_eq!(report(Some(Path::new("/p/shot.png")), true), "saved /p/shot.png\nredacted\n");
        let relative = report(Some(Path::new("shot.png")), false);
        assert!(relative.starts_with("saved /") && relative.ends_with("/shot.png\n"), "{relative}");
    }

    #[test]
    fn a_png_is_written_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("markup-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.png");
        let image = RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        write_png(&path, &image).unwrap();
        assert!(!partial(&path).exists());
        assert_eq!(image::open(&path).unwrap().to_rgba8(), image);
        let missing = dir.join("no/such/dir/out.png");
        assert!(write_png(&missing, &image).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
