//! Reads images with the built-in order (This phone: NPU, then CPU) and
//! prints, per image and run: who served, the stage timing as JSON, and the
//! kinds of private details found (never the text).
//!
//! usage: cargo run --release --example read -- [--runs N] IMAGE...

use std::time::{Duration, Instant};

use denial_ocr::{Chain, Request, Source, redact};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut runs = 1;
    if args.first().is_some_and(|a| a == "--runs") {
        runs = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
        args.drain(..2.min(args.len()));
    }
    let req = Request::redact(None);
    let mut chain = Chain::new(Source::default().entries(req.limit));
    for path in &args {
        let img = match image::open(path) {
            Ok(img) => img.to_rgba8(),
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        for run in 0..runs {
            let at = Instant::now();
            let mut notes = Vec::new();
            let result = chain.run(&img, &req, &mut |e| notes.push(format!("{e:?}")));
            let wall = at.elapsed();
            match result {
                Ok(read) => {
                    let kinds: Vec<&str> = redact::find(&read.page.lines)
                        .iter()
                        .map(|h| h.kind.label())
                        .collect();
                    let timing = read
                        .page
                        .timing
                        .map(|t| serde_json::to_string(&t).unwrap_or_default())
                        .unwrap_or_default();
                    println!(
                        "{path} run {run}: {} in {} ms, {} lines, hits {kinds:?}",
                        read.served_by,
                        ms(wall),
                        read.page.lines.len()
                    );
                    println!("  timing {timing}");
                }
                Err(failed) => println!("{path} run {run}: failed in {} ms: {failed}", ms(wall)),
            }
            for n in notes.iter().filter(|n| !n.starts_with("Served")) {
                println!("  {n}");
            }
        }
    }
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}
