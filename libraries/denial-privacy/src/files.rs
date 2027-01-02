//! Hide and restore a file in place: what `denial-redact hide` and
//! `restore` do, and what Markup's "Share hidden" and Undo call in-process.
//! A file is written through `<name>.partial` and a rename, so a reader
//! never sees half of it.

use std::path::Path;
use std::time::Instant;

use image::RgbaImage;

use crate::originals::{self, KEEP_MS, Kept, Store};
use crate::pixels;
use crate::recent::{Entry, Recent};
use crate::report::{Find, HideReport, KeptRef, RestoreReport, Skip, Status, Timing, VERSION, all_boxes};
use crate::settings::Context;

/// Why a file could not be read or written: exit 3.
#[derive(Debug)]
pub struct FileError(pub String);

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err(what: &str, path: &Path, e: impl std::fmt::Display) -> FileError {
    FileError(format!("{what} {}: {e}", path.display()))
}

/// Decodes the image in `bytes` (PNG or JPEG).
pub fn decode(bytes: &[u8], path: &Path) -> Result<RgbaImage, FileError> {
    image::load_from_memory(bytes).map(|i| i.to_rgba8()).map_err(|e| err("cannot decode", path, e))
}

/// `image` in the format its path names (PNG unless it says JPEG).
pub fn encode(image: &RgbaImage, path: &Path) -> Result<Vec<u8>, FileError> {
    let format = match image::ImageFormat::from_path(path) {
        Ok(image::ImageFormat::Jpeg) => image::ImageFormat::Jpeg,
        _ => image::ImageFormat::Png,
    };
    let mut out = std::io::Cursor::new(Vec::new());
    let result = if format == image::ImageFormat::Jpeg {
        image::DynamicImage::ImageRgba8(image.clone()).to_rgb8().write_to(&mut out, format)
    } else {
        image.write_to(&mut out, format)
    };
    result.map_err(|e| err("cannot encode", path, e))?;
    Ok(out.into_inner())
}

/// Replaces `path` with `bytes`, keeping the file's mode.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let tmp = originals::partial(path);
    std::fs::write(&tmp, bytes).map_err(|e| err("cannot write", &tmp, e))?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        err("cannot replace", path, e)
    })
}

/// Deletes stale kept originals; every command starts with it.
pub fn prune(store: Option<&Store>) {
    if let Some(s) = store {
        s.prune(originals::now_ms(), |p| p.exists());
    }
}

/// What a hide is asked to do.
pub struct HideJob<'a> {
    pub path: &'a Path,
    pub finds: &'a [Find],
    /// Image pixels per lp: the capture's scale.
    pub px_per_lp: f32,
    pub keep_original: bool,
    pub context: Context,
    /// Who read it and in how long, for the record.
    pub read_by: Option<String>,
    pub read_ms: Option<u32>,
}

/// Hides every find's boxes in the file, in place; keeps the original for
/// 24 h when asked. Nothing to hide leaves the file alone.
pub fn hide_file(job: &HideJob, store: Option<&Store>) -> Result<HideReport, FileError> {
    let start = Instant::now();
    prune(store);
    let abs = std::path::absolute(job.path).unwrap_or_else(|_| job.path.to_path_buf());
    let report = |status, count, sha256, original| HideReport {
        v: VERSION,
        command: "hide".into(),
        status,
        path: abs.display().to_string(),
        count,
        sha256,
        original,
        timing: Timing { total_ms: start.elapsed().as_millis() as u32, read_ms: job.read_ms },
        skip: None::<Skip>,
    };
    let bytes = std::fs::read(job.path).map_err(|e| err("cannot read", job.path, e))?;
    let base = decode(&bytes, job.path)?;
    let boxes = all_boxes(job.finds);
    if job.finds.is_empty() || boxes.is_empty() {
        return Ok(report(Status::Nothing, 0, None, None));
    }
    let hidden = pixels::hide_boxes(&base, &boxes, job.px_per_lp);
    let out = encode(&hidden, job.path)?;
    let sha = originals::sha256_hex(&out);
    let original = if job.keep_original {
        let store = store.ok_or_else(|| FileError("no state folder to keep the original in".into()))?;
        Some(replace_keeping(job.path, &bytes, &out, job.finds, store)?)
    } else {
        replace(job.path, &out)?;
        None
    };
    Recent::note(Entry { at_ms: originals::now_ms(), context: job.context, status: Status::Hidden, count: job.finds.len(), read_by: job.read_by.clone(), ms: job.read_ms, code: None, reason: None });
    Ok(report(Status::Hidden, job.finds.len(), Some(sha), original))
}

/// Keeps `original` (the file's bytes now) for 24 h under the hash of
/// `hidden`, then replaces the file with `hidden`. A failed write forgets
/// the kept copy again.
pub fn replace_keeping(path: &Path, original: &[u8], hidden: &[u8], finds: &[Find], store: &Store) -> Result<KeptRef, FileError> {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let sha = originals::sha256_hex(hidden);
    let at = originals::now_ms();
    let kept = Kept {
        v: VERSION,
        path: abs.display().to_string(),
        boxes: finds.iter().flat_map(|f| f.boxes.iter().copied()).collect(),
        kinds: finds.iter().map(|f| f.kind).collect(),
        count: finds.len(),
        at_ms: at,
        expires_ms: at + KEEP_MS,
        original_sha256: originals::sha256_hex(original),
    };
    let png = store.keep(&sha, original, &kept).map_err(|e| err("cannot keep the original of", path, e))?;
    if let Err(e) = replace(path, hidden) {
        store.remove(&sha);
        return Err(e);
    }
    Ok(KeptRef { path: png.display().to_string(), expires_ms: kept.expires_ms })
}

/// The kept original of the file as it is now, if any: its path and record.
pub fn kept_for(path: &Path, store: Option<&Store>) -> Option<(std::path::PathBuf, Kept)> {
    let bytes = std::fs::read(path).ok()?;
    store?.find(&originals::sha256_hex(&bytes), originals::now_ms())
}

/// Puts the kept original back over `path` and forgets it.
pub fn restore_file(path: &Path, context: Context, store: Option<&Store>) -> Result<RestoreReport, FileError> {
    prune(store);
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let bytes = std::fs::read(path).map_err(|e| err("cannot read", path, e))?;
    let sha = originals::sha256_hex(&bytes);
    let report = |status, count, sha256| RestoreReport { v: VERSION, command: "restore".into(), status, path: abs.display().to_string(), count, sha256 };
    let Some((png, kept)) = store.and_then(|s| s.find(&sha, originals::now_ms())) else {
        return Ok(report(Status::NoOriginal, 0, None));
    };
    let original = std::fs::read(&png).map_err(|e| err("cannot read", &png, e))?;
    replace(path, &original)?;
    if let Some(s) = store {
        s.remove(&sha);
    }
    Recent::note(Entry { at_ms: originals::now_ms(), context, status: Status::Restored, count: kept.count, read_by: None, ms: None, code: None, reason: None });
    Ok(report(Status::Restored, kept.count, Some(originals::sha256_hex(&original))))
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
