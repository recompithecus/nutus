//! What Share writes when it shares hidden: the file, and for a fresh
//! capture written over itself, its original kept 24 h for Undo. The
//! record in Settings › Privacy › Recent says "N hidden before sharing".

use std::path::Path;

use denial_privacy::files;
use denial_privacy::originals::{self, Store};
use denial_privacy::recent::{Entry, Recent};
use denial_privacy::report::{Find, Status};
use denial_privacy::settings::Context;
use image::RgbaImage;

use crate::save;

/// Writes the shared `image` to `path`. With finds hidden, `keep` keeps the
/// file's bytes from before (it is the source being overwritten).
pub fn write_shared(path: &Path, image: &RgbaImage, hidden: &[Find], keep: bool) -> Result<(), String> {
    let store = Store::user();
    match (keep, store.as_ref(), std::fs::read(path)) {
        (true, Some(store), Ok(original)) => {
            let png = save::png_bytes(image)?;
            files::replace_keeping(path, &original, &png, hidden, store).map_err(|e| e.to_string())?;
        }
        _ => save::write_png(path, image).map_err(|error| save::reason(&error))?,
    }
    if !hidden.is_empty() {
        Recent::note(Entry { at_ms: originals::now_ms(), context: Context::Share, status: Status::Hidden, count: hidden.len(), read_by: None, ms: None, code: None, reason: None });
    }
    Ok(())
}
