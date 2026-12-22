//! Pictures' thumbnails, as the freedesktop thumbnail spec keeps them:
//! `$XDG_CACHE_HOME/thumbnails/large/<md5 of the file URI>.png`, at most 256
//! on a side, with `Thumb::URI` and `Thumb::MTime`; one there for the same
//! mtime is taken as it is, else the picture is decoded and the thumbnail
//! written for the next program too. A video takes what another program
//! cached; nothing here decodes video. Everything here blocks: run it off
//! the main thread, one picture at a time.

use std::io::{BufWriter, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};
use md5::{Digest, Md5};

/// The long side of a "large" thumbnail: twice a phone tile, about.
pub const SIDE: u32 = 256;
/// Pictures larger than this are not decoded for a thumbnail.
const LARGEST: u64 = 64 << 20;

/// The `file://` URI of `path`, as the spec keys thumbnails by it: its bytes
/// outside the unreserved set and `/` percent-encoded.
pub fn uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(*byte as char);
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

/// Where the spec keeps the large thumbnail of `uri` under `cache`.
pub fn cache_path(cache: &Path, uri: &str) -> PathBuf {
    let digest = Md5::digest(uri.as_bytes());
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    cache.join("thumbnails/large").join(format!("{name}.png"))
}

/// `$XDG_CACHE_HOME`, else `~/.cache`.
pub fn cache_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cache")))
}

/// The thumbnail of `path` as GPUI draws it, or nothing when there is none
/// to be had. `decode` says whether this file may be decoded (a picture).
pub fn thumbnail(cache: &Path, path: &Path, decode: bool) -> Option<Arc<RenderImage>> {
    let metadata = std::fs::metadata(path).ok()?;
    let mtime = metadata.mtime();
    let uri = uri(path);
    let cached = cache_path(cache, &uri);
    if let Some(image) = read_cached(&cached, mtime) {
        return Some(render(image));
    }
    if !decode || metadata.len() > LARGEST {
        return None;
    }
    let small = image::open(path).ok()?.thumbnail(SIDE, SIDE).into_rgba8();
    if let Err(error) = write_cached(&cached, &small, &uri, mtime) {
        eprintln!("denial-polkit-agent: keeping a thumbnail: {error}");
    }
    Some(render(small))
}

/// A cached thumbnail, when it was made from the file as it is now.
fn read_cached(cached: &Path, mtime: i64) -> Option<RgbaImage> {
    let file = std::fs::File::open(cached).ok()?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let reader = decoder.read_info().ok()?;
    let fresh = reader
        .info()
        .uncompressed_latin1_text
        .iter()
        .any(|chunk| chunk.keyword == "Thumb::MTime" && chunk.text.trim() == mtime.to_string());
    if !fresh {
        return None;
    }
    drop(reader);
    image::open(cached).ok().map(|image| image.into_rgba8())
}

/// Writes the thumbnail as the spec asks: a PNG with the file's URI and
/// mtime, readable by its owner only, through a file beside it.
fn write_cached(cached: &Path, image: &RgbaImage, uri: &str, mtime: i64) -> std::io::Result<()> {
    let folder = cached
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(folder)?;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    let file = tempfile::NamedTempFile::new_in(folder)?;
    {
        let mut encoder = png::Encoder::new(
            BufWriter::new(file.as_file()),
            image.width(),
            image.height(),
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk("Thumb::URI".to_owned(), uri.to_owned())
            .map_err(std::io::Error::other)?;
        encoder
            .add_text_chunk("Thumb::MTime".to_owned(), mtime.to_string())
            .map_err(std::io::Error::other)?;
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer
            .write_image_data(image.as_raw())
            .map_err(std::io::Error::other)?;
        writer.finish().map_err(std::io::Error::other)?;
    }
    file.as_file().flush()?;
    file.persist(cached).map_err(|error| error.error)?;
    Ok(())
}

/// GPUI takes BGRA.
fn render(mut image: RgbaImage) -> Arc<RenderImage> {
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(image)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_are_keyed_as_the_spec_says() {
        // The spec's own example: file:///home/jens/photos/me.png.
        assert_eq!(
            cache_path(Path::new("/c"), "file:///home/jens/photos/me.png"),
            Path::new("/c/thumbnails/large/c6ee772d9e49320e97ec29a7eb5b1697.png")
        );
        assert_eq!(uri(Path::new("/a b/ü.png")), "file:///a%20b/%C3%BC.png");
    }

    #[test]
    fn a_picture_is_thumbnailed_once_and_cached_for_its_mtime() {
        let folder = tempfile::tempdir().unwrap();
        let picture = folder.path().join("shot.png");
        image::RgbaImage::from_pixel(1200, 600, image::Rgba([10, 20, 30, 255]))
            .save(&picture)
            .unwrap();
        let cache = folder.path().join("cache");
        let made = thumbnail(&cache, &picture, true).unwrap();
        let size = made.size(0);
        assert_eq!((size.width.0, size.height.0), (256, 128));
        let cached = cache_path(&cache, &uri(&picture));
        assert!(cached.exists());
        let mode = std::fs::metadata(&cached).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        // A video, or a picture not decoded, takes only what is cached.
        assert!(thumbnail(&cache, &picture, false).is_some());
        assert!(thumbnail(&cache, &folder.path().join("none.png"), true).is_none());
    }
}
