//! The engine seam: every OCR backend the chain can drive, and what one
//! request asks for.

use std::time::Instant;

use image::RgbaImage;

use crate::error::EngineError;
use crate::page::Page;

pub use denial_ai_providers::Reach;

/// What one read asks for. The limit comes from the user's per-task setting
/// (Settings: This phone / Your devices / Cloud); the request carries no
/// guess about where the image came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    /// The farthest the image may go. The chain never goes past it, also
    /// not when every allowed entry failed.
    pub limit: Reach,
    /// The caller needs word boxes (auto-redact does); entries that give
    /// only text are skipped.
    pub need_boxes: bool,
}

/// An OCR backend. One image at a time: the chain never calls two engines,
/// or one engine twice, at the same time.
pub trait Engine: Send {
    /// A short name for logs, such as `npud-ppocrv6s`.
    fn name(&self) -> &str;

    /// True when lines come back with word quads.
    fn boxes(&self) -> bool;

    /// Reads one image. Must give up with `Timeout` once `deadline` passes
    /// at the latest at its next stage boundary.
    fn recognise(&mut self, img: &RgbaImage, deadline: Instant) -> Result<Page, EngineError>;
}
