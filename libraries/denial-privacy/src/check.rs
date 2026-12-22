//! The check itself: read the image, find the private details the user
//! looks for, or say why it did not read.
//!
//! An automatic check (after a screenshot, before sharing, when Markup
//! opens an image) honours the context's switch and the battery rule, and
//! reads with This phone (NPU) only, within 1 s: never the CPU, which would
//! take 1-3 s and heat a phone that is already working. An interactive
//! check (the user asked: Check now, Hide without boxes) takes the normal
//! order, NPU then CPU, with no switch and no skip rule.

use std::time::Duration;

use denial_ocr::chain::Event;
use denial_ocr::page::Line;
use denial_ocr::redact::{self, Kind};
use denial_ocr::source::ROUTE_NPU;
use denial_ocr::{AllFailed, Chain, Entry, EngineError, Reach, Request, Source};
use image::RgbaImage;

use crate::conditions::Sysfs;
use crate::report::{BoxPx, CheckReport, Find, Skip, Status, Timing, VERSION};
use crate::settings::{Context, Detail, Settings};
use crate::words;

/// An automatic read's deadline on the NPU.
pub const AUTO_DEADLINE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Automatic,
    Interactive,
}

/// The readers a check of `mode` may use, in order.
pub fn readers(mode: Mode) -> Vec<Entry> {
    let mut entries = Source::default().entries(Reach::Phone);
    if mode == Mode::Automatic {
        entries.retain(|e| e.route == ROUTE_NPU);
        for e in &mut entries {
            e.budget = AUTO_DEADLINE;
        }
    }
    entries
}

/// The switch of What to look for a rule's kind belongs to.
pub fn detail_of(kind: Kind) -> Detail {
    match kind {
        Kind::Email => Detail::Email,
        Kind::Card => Detail::Card,
        Kind::Iban => Detail::Iban,
        Kind::Phone => Detail::Phone,
        Kind::Ip => Detail::Ip,
        Kind::Token | Kind::Secret => Detail::Key,
        Kind::OneTimeCode => Detail::Code,
    }
}

/// The finds on a read page that the user looks for, with their boxes.
pub fn finds_of(lines: &[Line], width: u32, height: u32, settings: &Settings) -> Vec<Find> {
    redact::find(lines)
        .iter()
        .filter_map(|hit| {
            let kind = detail_of(hit.kind);
            if !settings.looks_for(kind) {
                return None;
            }
            let boxes: Vec<BoxPx> = redact::boxes(hit, width, height)
                .into_iter()
                .filter(|r| r.w > 0.0 && r.h > 0.0)
                .map(|r| BoxPx { x: r.x, y: r.y, w: r.w, h: r.h })
                .collect();
            (!boxes.is_empty()).then(|| Find { kind, label: kind.label().into(), boxes })
        })
        .collect()
}

/// What one check came to.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub status: Status,
    pub finds: Vec<Find>,
    pub route: Option<String>,
    pub read_by: Option<String>,
    pub read_ms: Option<u32>,
    pub skip: Option<Skip>,
}

impl Checked {
    fn not_read(status: Status, skip: Skip) -> Self {
        Self { status, finds: Vec::new(), route: None, read_by: None, read_ms: None, skip: Some(skip) }
    }
}

/// Why an automatic read gave up, as a skip.
fn auto_skip(failed: &AllFailed) -> Skip {
    match failed.0.last().map(|(_, e)| e) {
        Some(EngineError::Timeout(m)) if m.contains("game") => Skip::new("npu-busy", "This phone (NPU) was busy: a game was using it"),
        Some(EngineError::Timeout(_)) => Skip::new("npu-busy", "This phone (NPU) was busy"),
        _ => Skip::new("npu-unavailable", "This phone (NPU) is not available"),
    }
}

/// Checks `img` for `context` with `chain` (built from `readers(mode)`).
pub fn check(img: &RgbaImage, context: Context, mode: Mode, settings: &Settings, sysfs: &Sysfs, chain: &mut Chain) -> Checked {
    if mode == Mode::Automatic {
        if !settings.on(context) {
            return Checked::not_read(Status::Off, Skip::new("off", "The switch is off"));
        }
        if let Some(skip) = sysfs.skip() {
            return Checked::not_read(Status::Skipped, skip);
        }
    }
    let mut events: Vec<Event> = Vec::new();
    let result = chain.run(img, &Request::redact(None), &mut |e| events.push(e.clone()));
    #[cfg(not(test))]
    if let Some(path) = denial_ocr::recent::Recent::default_path() {
        let service = format!("auto-{}", context.name());
        let _ = denial_ocr::recent::Recent::append(&path, denial_ocr::recent::Use::from_run(&service, &events, result.as_ref().err()));
    }
    match result {
        Ok(read) => {
            let finds = finds_of(&read.page.lines, img.width(), img.height(), settings);
            let status = if finds.is_empty() { Status::Nothing } else { Status::Found };
            Checked { status, finds, route: Some(read.served_by), read_by: Some(read.served_by_display), read_ms: Some(read.ms), skip: None }
        }
        Err(failed) if mode == Mode::Automatic => Checked::not_read(Status::Skipped, auto_skip(&failed)),
        Err(failed) => {
            let tried: Vec<String> = failed.tried().iter().map(|r| chain.display(r).to_string()).collect();
            let reason = if tried.is_empty() { "No reader is allowed for this".to_string() } else { format!("Couldn't read the text: tried {}", words::list(&tried)) };
            Checked::not_read(Status::Failed, Skip::new(failed.code(), reason))
        }
    }
}

/// The contract's report for a check of the file at `path`.
pub fn report(path: &str, img: &RgbaImage, context: Context, checked: Checked, total_ms: u32, preview: Option<String>) -> CheckReport {
    let count = checked.finds.len();
    let found = checked.status == Status::Found;
    let kinds: Vec<Detail> = checked.finds.iter().map(|f| f.kind).collect();
    CheckReport {
        v: VERSION,
        command: "check".into(),
        status: checked.status,
        context,
        path: path.into(),
        width: img.width(),
        height: img.height(),
        count,
        title: found.then(|| words::title(count)),
        kinds_text: found.then(|| words::kinds_text(&kinds)),
        finds: checked.finds,
        route: checked.route,
        read_by: checked.read_by,
        timing: Timing { total_ms, read_ms: checked.read_ms },
        preview: if found { preview } else { None },
        skip: checked.skip,
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
