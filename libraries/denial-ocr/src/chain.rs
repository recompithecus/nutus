//! The fallback order: one image is read by the first entry that works.
//!
//! Modelled on speechd's chain (`speechd/src/chain.rs`), for a one-shot job:
//! there is no stream to keep, so a failed entry hands the same image to the
//! next one. Rules:
//!
//! - One entry at a time, never two at once (no racing the NPU against the
//!   CPU: that doubles the heat for a job of a tenth of a second).
//! - Only entries within the request's limit run. When all of them fail,
//!   the chain stops with `AllFailed`; it never widens the limit by itself.
//! - Entries that give no word boxes are skipped when the caller needs them.
//!
//! The chain keeps its entries between reads, so an engine may keep its
//! models loaded (the NPU entry keeps its npud contexts).

use std::time::{Duration, Instant};

use image::RgbaImage;

use crate::engine::{Engine, Reach, Request};
use crate::error::{AllFailed, EngineError};
use crate::page::Page;

/// One configured route, ready to run.
pub struct Entry {
    /// Route id, `<provider>/<model>`, such as `phone-npu/ppocrv6-small`.
    pub route: String,
    /// What the user calls the provider, such as "This phone (NPU)".
    pub display: String,
    pub reach: Reach,
    /// How long this entry may take for one image.
    pub budget: Duration,
    pub engine: Box<dyn Engine>,
}

/// Why an entry was passed over without being tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// Its reach is past the request's limit.
    NotAllowed,
    /// The caller needs word boxes and this entry gives none.
    NoBoxes,
}

impl Skip {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotAllowed => "not-allowed",
            Self::NoBoxes => "no-boxes",
        }
    }
}

/// Something the chain reports while it runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Skipped {
        route: String,
        why: Skip,
    },
    /// `from` failed and `to` is next.
    Failover {
        from: String,
        to: String,
        error: EngineError,
    },
    /// `route` read the image in `ms`.
    Served {
        route: String,
        ms: u32,
    },
}

/// A read that worked.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub page: Page,
    pub served_by: String,
    /// The serving entry's display name, for "Read by …".
    pub served_by_display: String,
    pub ms: u32,
}

pub struct Chain {
    pub(crate) entries: Vec<Entry>,
    pub(crate) registry: Option<std::sync::Arc<denial_ai_providers::Registry>>,
}

impl Chain {
    pub fn new(entries: Vec<Entry>) -> Self {
        Self {
            entries,
            registry: None,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The display name of a route, or the route itself.
    pub fn display<'a>(&'a self, route: &'a str) -> &'a str {
        self.entries
            .iter()
            .find(|e| e.route == route)
            .map_or(route, |e| e.display.as_str())
    }

    /// Reads `img` with the first allowed entry that works. `on_event` hears
    /// each skip, failover and the final serve as they happen.
    pub(crate) fn run(
        &mut self,
        img: &RgbaImage,
        req: &Request,
        on_event: &mut dyn FnMut(&Event),
    ) -> Result<Read, AllFailed> {
        let allowed: Vec<usize> = (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                let why = if e.reach > req.limit {
                    Some(Skip::NotAllowed)
                } else if req.need_boxes && !e.engine.boxes() {
                    Some(Skip::NoBoxes)
                } else {
                    None
                };
                if let Some(why) = why {
                    on_event(&Event::Skipped {
                        route: e.route.clone(),
                        why,
                    });
                }
                why.is_none()
            })
            .collect();
        self.attempt(img, &allowed, on_event)
    }

    pub(crate) fn attempt(
        &mut self,
        img: &RgbaImage,
        allowed: &[usize],
        on_event: &mut dyn FnMut(&Event),
    ) -> Result<Read, AllFailed> {
        let mut failures = Vec::new();
        for (n, &i) in allowed.iter().enumerate() {
            let entry = &mut self.entries[i];
            let start = Instant::now();
            match entry
                .engine
                .recognise(img, start.checked_add(entry.budget).unwrap_or(start))
            {
                Ok(page) => {
                    let ms = start.elapsed().as_millis().min(u32::MAX as u128) as u32;
                    on_event(&Event::Served {
                        route: entry.route.clone(),
                        ms,
                    });
                    return Ok(Read {
                        page,
                        served_by: entry.route.clone(),
                        served_by_display: entry.display.clone(),
                        ms,
                    });
                }
                Err(error) => {
                    let from = entry.route.clone();
                    if let Some(&next) = allowed.get(n + 1) {
                        on_event(&Event::Failover {
                            from: from.clone(),
                            to: self.entries[next].route.clone(),
                            error: error.clone(),
                        });
                    }
                    failures.push((from, error));
                }
            }
        }
        Err(AllFailed(failures))
    }

    /// One line for the user when the chain fell back, or `None`: a read
    /// served as planned says nothing (concept rule: say it only when it
    /// matters).
    pub fn notice(&self, event: &Event) -> Option<String> {
        let Event::Failover { from, to, error } = event else {
            return None;
        };
        let why = match error {
            EngineError::Timeout(_) => "was busy",
            EngineError::Unreachable(_) => "is not answering",
            EngineError::NoModel(_) => "has no model for this",
            EngineError::Auth(_) => "refused the key",
            EngineError::RateLimited(_) => "asked to slow down",
            EngineError::ServerError(_) | EngineError::Failed(_) => "failed",
        };
        Some(format!(
            "{} {why}, so {} is reading it",
            self.display(from),
            self.display(to)
        ))
    }
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod tests;
