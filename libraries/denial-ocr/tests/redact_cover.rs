//! Every redaction box covers the whole of its match on the demo screen
//! (tests/fixtures/pii-demo.png, made-up data): no ink of a matched word may
//! show beside its box. Needs the CPU set: `DENIAL_OCR_CPU_MODELS` and
//! `ORT_DYLIB_PATH`, as tests/cpu_e2e.rs.

#![cfg(feature = "cpu")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use denial_ocr::cpu::{CpuBackend, default_library_paths};
use denial_ocr::pipeline::PipelineEngine;
use denial_ocr::{Engine, redact};
use image::RgbaImage;

/// Text is light on dark bubbles: a pixel is ink above this luminance.
const INK: u32 = 120;
/// Words are further apart than this, letters closer.
const GAP: u32 = 8;

fn ink_columns(img: &RgbaImage, y0: u32, y1: u32) -> Vec<bool> {
    (0..img.width())
        .map(|x| {
            (y0..y1.min(img.height())).any(|y| {
                let p = img.get_pixel(x, y).0;
                (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10 > INK
            })
        })
        .collect()
}

/// The ink run around [x0, x1]: extended through gaps narrower than GAP.
fn word_ink(cols: &[bool], x0: u32, x1: u32) -> (u32, u32) {
    let inked: Vec<u32> = (x0..=x1.min(cols.len() as u32 - 1))
        .filter(|&x| cols[x as usize])
        .collect();
    let (mut lo, mut hi) = (*inked.first().unwrap_or(&x0), *inked.last().unwrap_or(&x1));
    loop {
        let next = (hi + 1..(hi + 1 + GAP).min(cols.len() as u32)).find(|&x| cols[x as usize]);
        match next {
            Some(x) => hi = x,
            None => break,
        }
    }
    loop {
        let prev = (lo.saturating_sub(GAP)..lo)
            .rev()
            .find(|&x| cols[x as usize]);
        match prev {
            Some(x) => lo = x,
            None => break,
        }
    }
    (lo, hi)
}

#[test]
fn every_box_covers_its_whole_match() {
    let Some(models) = std::env::var_os("DENIAL_OCR_CPU_MODELS").map(PathBuf::from) else {
        eprintln!("skipped: DENIAL_OCR_CPU_MODELS not set");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pii-demo.png");
    let img = image::open(path).unwrap().to_rgba8();
    let mut engine = PipelineEngine::new(
        CpuBackend::new(models.clone(), default_library_paths()),
        models.join("rec.yml"),
    );
    let page = engine
        .recognise(&img, Instant::now() + Duration::from_secs(120))
        .expect("cpu read");
    let hits = redact::find(&page.lines);
    let kinds: Vec<&str> = hits.iter().map(|h| h.kind.label()).collect();
    assert_eq!(
        kinds,
        [
            "Email",
            "Phone number",
            "Card number",
            "IBAN",
            "IP address",
            "Key",
            "Code"
        ]
    );
    let (mut short, mut over) = (Vec::new(), Vec::new());
    for hit in &hits {
        let rects = redact::boxes(hit, img.width(), img.height());
        // The match's ink: the runs under its word quads, together.
        let (y0, y1) = (
            rects.iter().map(|r| r.y).fold(f32::MAX, f32::min) as u32,
            rects.iter().map(|r| r.y + r.h).fold(0.0, f32::max) as u32,
        );
        let cols = ink_columns(&img, y0, y1);
        for (q, r) in hit.words.iter().zip(&rects) {
            let (qx0, qx1) = (
                q.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
                q.iter().map(|p| p[0]).fold(0.0, f32::max),
            );
            let (lo, hi) = word_ink(&cols, qx0 as u32, qx1 as u32);
            let (bx0, bx1) = (r.x.floor() as u32, (r.x + r.w).ceil() as u32);
            eprintln!("{}: ink {lo}..{hi}, box {bx0}..{bx1}", hit.kind.label());
            if lo < bx0 || hi >= bx1 {
                short.push(format!(
                    "{} ink {lo}..{hi} box {bx0}..{bx1}",
                    hit.kind.label()
                ));
            }
            // Nor may a box reach into the words beside it.
            let foreign = (bx0..lo)
                .chain(hi + 1..bx1.min(img.width()))
                .filter(|&x| cols[x as usize])
                .count();
            if foreign > 0 {
                over.push(format!(
                    "{} covers {foreign} ink columns of a neighbour",
                    hit.kind.label()
                ));
            }
        }
    }
    assert!(short.is_empty(), "ink outside its box: {short:?}");
    assert!(over.is_empty(), "{over:?}");
}
