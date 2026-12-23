//! Private details in images: the automatic check after a screenshot,
//! before sharing and when Markup opens an image, and how details are
//! hidden.
//!
//! - `pixels`: hiding in pixels. Markup's canvas, its saved file and
//!   `denial-redact` all hide through it, so a preview is what is written.
//! - `settings`: the user's switches and What to look for, read from
//!   Denial's settings document by one loader.
//! - `check` (feature `check`): read, find, or say why not.
//! - `conditions`: the skip rule (a low battery without external power).
//! - `report`: the JSON `denial-redact` prints.
//! - `originals`: the unhidden file kept 24 h for Undo.
//! - `recent`: the record Settings › Privacy › Recent shows.
//! - `words`: what every surface says about finds.

#[cfg(feature = "check")]
pub mod check;
pub mod conditions;
pub mod files;
pub mod originals;
pub mod pixels;
pub mod recent;
pub mod report;
pub mod settings;
pub mod words;
