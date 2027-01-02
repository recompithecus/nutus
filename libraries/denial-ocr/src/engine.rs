//! The engine seam: every OCR backend the chain can drive, and what one
//! request asks for.

use std::time::Instant;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::page::Page;

/// Where a provider sends the image. Ordered: a request's limit allows every
/// reach up to and including it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    /// The image never leaves the phone (NPU, CPU).
    Phone,
    /// The user's own machines (a server on the tailnet).
    Devices,
    /// Anyone else's servers.
    Cloud,
}

/// What one read asks for. The limit comes from the user's per-task setting
/// (Settings: This phone / Your devices / Cloud); the request carries no
/// guess about where the image came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// The farthest the image may go. The chain never goes past it, also
    /// not when every allowed entry failed.
    pub limit: Reach,
    /// The caller needs word boxes (auto-redact does); entries that give
    /// only text are skipped.
    pub need_boxes: bool,
}

impl Request {
    /// Markup's auto-redact. `limit`: the user's setting for it, or `None`
    /// for the default, which is This phone.
    pub fn redact(limit: Option<Reach>) -> Self {
        Self {
            limit: limit.unwrap_or(Reach::Phone),
            need_boxes: true,
        }
    }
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
