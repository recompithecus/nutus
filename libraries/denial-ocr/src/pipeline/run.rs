//! One read, stage by stage, with each step timed on its own.
//!
//! The recogniser's batches are planned from the line quads alone, then a
//! second thread crops and prepares them one batch ahead while the network
//! runs the current one (a bounded channel of one batch). On the phone the
//! CPU steps run up to 3x slower right after NPU work when they wait idle
//! (inferred: a lower clock), so keeping the CPU side busy while npud runs
//! is the point, as is spreading the detector's pre-processing over cores.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use image::RgbaImage;

use super::{Backend, BackendTiming, det, rec};
use crate::error::EngineError;
use crate::page::{Line, Page, Quad, Timing};

fn check(deadline: Instant, stage: &str) -> Result<(), EngineError> {
    if Instant::now() > deadline {
        return Err(EngineError::Timeout(format!("out of time before {stage}")));
    }
    Ok(())
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// One recogniser batch: its bucket and the lines in it.
struct Batch {
    width: usize,
    size: usize,
    ids: Vec<usize>,
}

/// A batch made ready by the preparing thread.
struct Ready {
    input: Vec<f32>,
    /// Per line: the input width the text takes, and whether it was turned.
    used: Vec<(usize, bool)>,
}

/// How many threads prepare batches: enough to keep ahead of an NPU batch
/// (about 7-10 ms on asama against about 9 ms to prepare one on aka), never
/// more than the batches or the cores left beside the network's thread.
fn preparers(batches: usize) -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    batches.clamp(1, 3).min(cores.saturating_sub(1).max(1))
}

/// Groups lines by bucket, in bucket order, `size` lines a batch.
fn plan(boxes: &[(Quad, f32)], buckets: &[(usize, usize)]) -> Vec<Batch> {
    let widths: Vec<usize> = buckets.iter().map(|b| b.0).collect();
    let chosen: Vec<usize> = boxes
        .iter()
        .map(|(q, _)| rec::bucket_for(q, &widths))
        .collect();
    let mut out = Vec::new();
    for &(width, size) in buckets {
        let ids: Vec<usize> = (0..boxes.len()).filter(|&i| chosen[i] == width).collect();
        for chunk in ids.chunks(size.max(1)) {
            out.push(Batch {
                width,
                size: size.max(1),
                ids: chunk.to_vec(),
            });
        }
    }
    out
}

fn prepare(img: &RgbaImage, boxes: &[(Quad, f32)], b: &Batch) -> Ready {
    let per = 3 * rec::REC_H * b.width;
    let mut input = vec![0f32; b.size * per];
    let used = b
        .ids
        .iter()
        .enumerate()
        .map(|(j, &i)| {
            let crop = rec::crop_quad(img, &boxes[i].0);
            (
                rec::preprocess_into(&crop.img, b.width, &mut input[j * per..(j + 1) * per]),
                crop.rotated,
            )
        })
        .collect();
    Ready { input, used }
}

fn add(t: &mut (Duration, Duration, Duration), b: BackendTiming) {
    t.0 += b.write;
    t.1 += b.exec;
    t.2 += b.read;
}

pub(super) fn read<B: Backend>(
    backend: &mut B,
    classes: &[String],
    params: &det::DbParams,
    img: &RgbaImage,
    deadline: Instant,
) -> Result<Page, EngineError> {
    let start = Instant::now();
    let mut t = Timing::default();
    let shapes = backend.prepare(deadline)?;
    check(deadline, "the detector")?;

    let at = Instant::now();
    let (input, scale) = det::preprocess(img, shapes.det_h, shapes.det_w);
    t.det_pre = ms(at.elapsed());
    let prob = backend.detect(&input, deadline)?;
    drop(input);
    let split = backend.last_timing();
    (t.det_write, t.det_exec, t.det_read) = (ms(split.write), ms(split.exec), ms(split.read));
    if prob.len() != shapes.det_h * shapes.det_w {
        return Err(EngineError::Failed(format!(
            "detector gave {} values",
            prob.len()
        )));
    }
    let at = Instant::now();
    let boxes = det::postprocess(
        &prob,
        shapes.det_w,
        shapes.det_h,
        scale,
        img.width(),
        img.height(),
        params,
    );
    t.det_post = ms(at.elapsed());
    check(deadline, "the recogniser")?;

    let batches = plan(&boxes, &shapes.buckets);
    let mut lines: Vec<Option<Line>> = vec![None; boxes.len()];
    let mut rec_split = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let (mut wait, mut post) = (Duration::ZERO, Duration::ZERO);
    let workers = preparers(batches.len());
    let outcome = std::thread::scope(|s| {
        // Worker k prepares batches k, k + n, k + 2n, ... one ahead each, so
        // n batches are in hand while the network runs; the network side
        // takes them in order.
        let (boxes_ref, batches_ref) = (&boxes, &batches);
        let mut rxs = Vec::with_capacity(workers);
        let mut handles = Vec::with_capacity(workers);
        for k in 0..workers {
            let (tx, rx) = mpsc::sync_channel::<Ready>(1);
            rxs.push(rx);
            handles.push(s.spawn(move || {
                let mut busy = Duration::ZERO;
                for b in batches_ref.iter().skip(k).step_by(workers) {
                    let at = Instant::now();
                    let ready = prepare(img, boxes_ref, b);
                    busy += at.elapsed();
                    if tx.send(ready).is_err() {
                        break; // the network side stopped
                    }
                }
                busy
            }));
        }
        let mut result = Ok(());
        for (n, b) in batches.iter().enumerate() {
            let at = Instant::now();
            let Ok(ready) = rxs[n % workers].recv() else {
                break;
            };
            wait += at.elapsed();
            if let Err(e) = check(deadline, "a recogniser batch").and_then(|_| {
                run_batch(
                    backend, classes, &boxes, b, &ready, deadline, &mut lines, &mut post,
                )
            }) {
                result = Err(e);
                break;
            }
            add(&mut rec_split, backend.last_timing());
        }
        drop(rxs);
        let busy = handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .sum::<Duration>();
        result.map(|_| busy)
    });
    let busy = outcome?;
    (t.rec_prep, t.rec_wait, t.rec_post) = (ms(busy), ms(wait), ms(post));
    (t.rec_write, t.rec_exec, t.rec_read) = (ms(rec_split.0), ms(rec_split.1), ms(rec_split.2));
    t.batches = batches.len() as u32;
    t.lines = boxes.len() as u32;
    t.total = ms(start.elapsed());
    let lines: Vec<Line> = lines
        .into_iter()
        .flatten()
        .filter(|l| !l.text.is_empty())
        .collect();
    Ok(Page {
        lines,
        timing: Some(t),
    })
}

/// Runs one batch on the network and decodes its lines.
#[allow(clippy::too_many_arguments)]
fn run_batch<B: Backend>(
    backend: &mut B,
    classes: &[String],
    boxes: &[(Quad, f32)],
    b: &Batch,
    ready: &Ready,
    deadline: Instant,
    lines: &mut [Option<Line>],
    post: &mut Duration,
) -> Result<(), EngineError> {
    let (idx, conf) = backend.recognise(b.width, &ready.input, deadline)?;
    if idx.len() != conf.len() || idx.len() % b.size != 0 || idx.is_empty() {
        return Err(EngineError::Failed(format!(
            "recogniser gave {} / {} values",
            idx.len(),
            conf.len()
        )));
    }
    let at = Instant::now();
    let steps = idx.len() / b.size;
    for (j, &i) in b.ids.iter().enumerate() {
        let r = j * steps..(j + 1) * steps;
        let d = rec::ctc_decode(&idx[r.clone()], &conf[r], classes);
        let (used, rotated) = ready.used[j];
        let quad = boxes[i].0;
        let words = rec::words(&d, steps, used, b.width, &quad, rotated);
        let round1 = |v: f32| (v * 10.0).round() / 10.0;
        lines[i] = Some(Line {
            text: d.text(),
            score: d.score(),
            quad: quad.map(|p| p.map(round1)),
            words,
        });
    }
    *post += at.elapsed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Shapes;

    /// An NPU-like backend: 64 text bars, and recogniser batches that take
    /// `exec` each, as npud's do (7-10 ms).
    struct Slow {
        exec: Duration,
    }

    const H: usize = 2688;
    const W: usize = 1216;

    impl Backend for Slow {
        fn name(&self) -> &str {
            "slow"
        }
        fn prepare(&mut self, _: Instant) -> Result<Shapes, EngineError> {
            Ok(Shapes {
                det_h: H,
                det_w: W,
                buckets: vec![(320, 8), (800, 4), (1600, 2)],
            })
        }
        fn detect(&mut self, _: &[f32], _: Instant) -> Result<Vec<f32>, EngineError> {
            let mut prob = vec![0f32; H * W];
            for n in 0..64 {
                let (y0, len) = (20 + n * 40, 100 + (n * 37) % 900);
                for y in y0..y0 + 16 {
                    prob[y * W + 20..y * W + 20 + len].fill(0.9);
                }
            }
            Ok(prob)
        }
        fn recognise(
            &mut self,
            width: usize,
            input: &[f32],
            _: Instant,
        ) -> Result<(Vec<i64>, Vec<f32>), EngineError> {
            std::thread::sleep(self.exec);
            let n = input.len() / (3 * rec::REC_H * width) * (width / 8);
            Ok((vec![1; n], vec![0.9; n]))
        }
    }

    /// The preparing threads keep ahead of the network: the network side
    /// waits for far less than the preparation takes.
    #[test]
    fn preparation_overlaps_the_network() {
        let img = RgbaImage::from_fn(W as u32, H as u32, |x, y| {
            image::Rgba([(x * 7 + y * 3) as u8, (x ^ y) as u8, (y * 5) as u8, 255])
        });
        let classes: Vec<String> = ["<blank>", "a", " "]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut slow = Slow {
            exec: Duration::from_millis(8),
        };
        let page = read(
            &mut slow,
            &classes,
            &det::DbParams::default(),
            &img,
            Instant::now() + Duration::from_secs(60),
        )
        .unwrap();
        let t = page.timing.unwrap();
        eprintln!("overlap: {t:?}");
        assert_eq!(t.lines, 64);
        assert!(t.batches >= 8);
        assert!(
            t.rec_wait < 0.5 * t.rec_prep.max(1.0) + 15.0,
            "waited {} ms for {} ms of preparation",
            t.rec_wait,
            t.rec_prep
        );
    }

    #[test]
    fn batches_follow_buckets_and_sizes() {
        let line = |w: f32, h: f32| ([[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], 0.9);
        // 48 / 20 * w: 100 -> 240 (320), 300 -> 720 (800), 600 -> 1440 (1600).
        let boxes = vec![
            line(100.0, 20.0),
            line(300.0, 20.0),
            line(110.0, 20.0),
            line(600.0, 20.0),
            line(90.0, 20.0),
        ];
        let b = plan(&boxes, &[(320, 2), (800, 4), (1600, 2)]);
        let got: Vec<(usize, Vec<usize>)> = b.iter().map(|b| (b.width, b.ids.clone())).collect();
        assert_eq!(
            got,
            [
                (320, vec![0, 2]),
                (320, vec![4]),
                (800, vec![1]),
                (1600, vec![3])
            ]
        );
        // The planned bucket is the one the crop itself picks.
        let img = RgbaImage::new(700, 40);
        for (q, _) in &boxes {
            let c = rec::crop_quad(&img, q);
            assert_eq!(
                rec::pick_bucket(&c.img, &[320, 800, 1600]),
                rec::bucket_for(q, &[320, 800, 1600])
            );
        }
    }
}
