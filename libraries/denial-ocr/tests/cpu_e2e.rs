//! The CPU entry end to end against phase 1's Python pipeline (same models,
//! fp32, ONNX Runtime on the CPU). Runs only when given the files:
//!
//! - `DENIAL_OCR_CPU_MODELS`: `det.onnx`, `rec_<W>.onnx`, `rec.yml`
//! - `ORT_DYLIB_PATH`: `libonnxruntime.so`
//! - `DENIAL_OCR_IMAGES`: PNG/JPEG files
//! - `DENIAL_OCR_EXPECT`: phase 1 JSON per image stem (optional)
//!
//! Prints per image: lines, ms, and the word-bag F1 against phase 1.

#![cfg(feature = "cpu")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use denial_ocr::cpu::{CpuBackend, default_library_paths};
use denial_ocr::pipeline::PipelineEngine;
use denial_ocr::{Engine, Line, redact};

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from)
}

fn bag(lines: &[Line]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for l in lines {
        for w in l.text.split_whitespace() {
            *m.entry(w.to_string()).or_default() += 1;
        }
    }
    m
}

fn f1(a: &HashMap<String, usize>, b: &HashMap<String, usize>) -> f64 {
    let common: usize = a.iter().map(|(k, &n)| n.min(*b.get(k).unwrap_or(&0))).sum();
    let (na, nb): (usize, usize) = (a.values().sum(), b.values().sum());
    if na + nb == 0 {
        return 1.0;
    }
    2.0 * common as f64 / (na + nb) as f64
}

/// `DENIAL_OCR_DECODE_PAIR=photo.jpg:reference.png`: how far the image
/// crate's decode of a JPEG is from a reference decode (OpenCV's, saved
/// losslessly), per channel.
#[test]
fn decode_matches_reference() {
    let Some(pair) = std::env::var("DENIAL_OCR_DECODE_PAIR").ok() else {
        return;
    };
    let (a, b) = pair.split_once(':').unwrap();
    let (a, b) = (
        image::open(a).unwrap().to_rgba8(),
        image::open(b).unwrap().to_rgba8(),
    );
    assert_eq!(a.dimensions(), b.dimensions());
    let (mut sum, mut max, mut over) = (0u64, 0u8, 0u64);
    for (p, q) in a.pixels().zip(b.pixels()) {
        for c in 0..3 {
            let d = p.0[c].abs_diff(q.0[c]);
            sum += d as u64;
            max = max.max(d);
            over += u64::from(d > 8);
        }
    }
    let n = (a.width() * a.height() * 3) as f64;
    eprintln!(
        "decode: mean |diff| {:.3}, max {max}, share over 8: {:.5}",
        sum as f64 / n,
        over as f64 / n
    );
}

/// `DENIAL_OCR_CROP_CHECK=image:quad.json:crop.png:crop48.png`: the crop of
/// one line and its 48-high input against PaddleOCR's (cv2) for the same quad.
#[test]
fn crop_matches_reference() {
    let Some(spec) = std::env::var("DENIAL_OCR_CROP_CHECK").ok() else {
        return;
    };
    let parts: Vec<&str> = spec.split(':').collect();
    let img = image::open(parts[0]).unwrap().to_rgba8();
    let quad: denial_ocr::Quad =
        serde_json::from_str(&std::fs::read_to_string(parts[1]).unwrap()).unwrap();
    let diff = |a: &image::RgbaImage, b: &image::RgbaImage, what: &str| {
        assert_eq!(a.dimensions(), b.dimensions(), "{what} size");
        let (mut sum, mut max) = (0u64, 0u8);
        for (p, q) in a.pixels().zip(b.pixels()) {
            for c in 0..3 {
                let d = p.0[c].abs_diff(q.0[c]);
                sum += d as u64;
                max = max.max(d);
            }
        }
        eprintln!(
            "{what}: mean |diff| {:.3}, max {max}",
            sum as f64 / (a.width() * a.height() * 3) as f64
        );
    };
    let crop = denial_ocr::pipeline::rec::crop_quad(&img, &quad);
    diff(
        &crop.img,
        &image::open(parts[2]).unwrap().to_rgba8(),
        "crop",
    );
    let want48 = image::open(parts[3]).unwrap().to_rgba8();
    let got48 = denial_ocr::pipeline::resize::bilinear(&crop.img, want48.width(), 48);
    diff(&got48, &want48, "crop48");
}

#[derive(serde::Deserialize)]
struct OcrJson {
    lines: Vec<Line>,
}

#[test]
fn cpu_entry_matches_phase_one() {
    let (Some(models), Some(images)) = (env("DENIAL_OCR_CPU_MODELS"), env("DENIAL_OCR_IMAGES"))
    else {
        eprintln!("skipped: DENIAL_OCR_CPU_MODELS / DENIAL_OCR_IMAGES not set");
        return;
    };
    let expect = env("DENIAL_OCR_EXPECT");
    let mut engine = PipelineEngine::new(
        CpuBackend::new(models.clone(), default_library_paths()),
        models.join("rec.yml"),
    );
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&images)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let mut scores = Vec::new();
    for path in paths {
        let Ok(img) = image::open(&path) else {
            continue;
        };
        let img = img.to_rgba8();
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let t = Instant::now();
        let page = engine
            .recognise(&img, Instant::now() + Duration::from_secs(120))
            .expect("cpu read");
        let ms = t.elapsed().as_millis();
        if let Some(dir) = env("DENIAL_OCR_DUMP") {
            let json = serde_json::json!({ "lines": page.lines });
            std::fs::write(
                dir.join(format!("{stem}.json")),
                serde_json::to_string_pretty(&json).unwrap(),
            )
            .unwrap();
        }
        let mut line = format!("{stem}: {} lines, {ms} ms", page.lines.len());
        if let Some(e) = expect
            .as_ref()
            .map(|d| d.join(format!("{stem}.json")))
            .filter(|p| p.exists())
        {
            let want: OcrJson = serde_json::from_str(&std::fs::read_to_string(e).unwrap()).unwrap();
            let s = f1(&bag(&page.lines), &bag(&want.lines));
            line += &format!(", F1 {s:.3} vs phase 1 ({} lines)", want.lines.len());
            if std::env::var_os("DENIAL_OCR_DIFF").is_some() {
                let (a, b) = (bag(&page.lines), bag(&want.lines));
                let only = |x: &HashMap<String, usize>, y: &HashMap<String, usize>| {
                    let mut v: Vec<String> = x
                        .iter()
                        .filter(|(k, n)| y.get(*k).unwrap_or(&0) < *n)
                        .map(|(k, _)| k.clone())
                        .collect();
                    v.sort();
                    v
                };
                line += &format!(
                    "\n  only here: {:?}\n  only phase 1: {:?}",
                    only(&a, &b),
                    only(&b, &a)
                );
            }
            scores.push(s);
        }
        if stem.contains("pii") {
            let kinds: Vec<_> = redact::find(&page.lines)
                .iter()
                .map(|h| h.kind.label())
                .collect();
            line += &format!(", redact hits {kinds:?}");
            assert_eq!(kinds.len(), 7, "the fake PII screen has 7 details");
        }
        eprintln!("{line}");
    }
    if !scores.is_empty() {
        let mean = scores.iter().sum::<f64>() / scores.len() as f64;
        eprintln!("mean F1 vs phase 1: {mean:.3} over {} images", scores.len());
        assert!(mean >= 0.95, "mean F1 {mean:.3}");
    }
}
