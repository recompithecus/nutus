//! The detector's side: fitting the image into its fixed input, and DB
//! post-processing of the probability map into line quads (PaddleOCR's
//! `DBPostProcess`, quad mode; the phase 1 `ocr_pipeline.py` port).

use std::collections::VecDeque;

use image::RgbaImage;

use super::geom::{self, Pt};
use super::resize;
use crate::page::Quad;

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// DB thresholds; the defaults are PP-OCRv6's `det.yml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DbParams {
    pub thresh: f32,
    pub box_thresh: f32,
    pub unclip_ratio: f32,
    /// Detector pixels by which the map is widened to the left and the right
    /// before regions are looked for. Small text comes out faint and in pieces:
    /// the pieces fall under `box_thresh`, and what is left ends inside a letter.
    /// Lines on one row that are less than twice this apart become one.
    pub join: usize,
    pub min_size: f32,
    pub max_candidates: usize,
}

impl Default for DbParams {
    fn default() -> Self {
        Self {
            thresh: 0.2,
            box_thresh: 0.45,
            unclip_ratio: 1.4,
            join: 16,
            min_size: 3.0,
            max_candidates: 3000,
        }
    }
}

/// The image fitted top-left into `w` x `h` (aspect kept, zero padding),
/// normalised, CHW, in the BGR channel order PaddleOCR trains with.
/// Returns the tensor and the scale from image to input pixels.
pub fn preprocess(img: &RgbaImage, h: usize, w: usize) -> (Vec<f32>, f32) {
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let scale = (h as f32 / ih as f32).min(w as f32 / iw as f32);
    let nw = ((iw as f32 * scale).round_ties_even() as usize).clamp(1, w);
    let nh = ((ih as f32 * scale).round_ties_even() as usize).clamp(1, h);
    let fitted;
    let src = if (nw, nh) == (iw, ih) {
        img
    } else {
        fitted = resize::area(img, nw as u32, nh as u32);
        &fitted
    };
    let plane = w * h;
    let mut out = vec![0f32; 3 * plane];
    // A lookup per channel and byte value: one load per sample.
    let lut: [[f32; 256]; 3] =
        std::array::from_fn(|c| std::array::from_fn(|v| (v as f32 / 255.0 - MEAN[c]) / STD[c]));
    // Rows in bands, one thread each: this step is the largest CPU cost
    // of a read (about 30-100 ms on the phone in one thread).
    let (b, rest) = out.split_at_mut(plane);
    let (g, r) = rest.split_at_mut(plane);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 8);
    let band = src.height().div_ceil(threads as u32).max(1) as usize;
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let raw = src.as_raw();
    std::thread::scope(|s| {
        let bands = b
            .chunks_mut(band * w)
            .zip(g.chunks_mut(band * w))
            .zip(r.chunks_mut(band * w));
        for (n, ((b, g), r)) in bands.enumerate() {
            let lut = &lut;
            let y0 = n * band;
            if y0 >= sh {
                break;
            }
            s.spawn(move || {
                for y in y0..(y0 + band).min(sh) {
                    let row = &raw[y * sw * 4..(y + 1) * sw * 4];
                    let o = (y - y0) * w;
                    for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
                        // Channel c of the tensor is B, G, R for c = 0, 1, 2.
                        b[o + x] = lut[0][p[2] as usize];
                        g[o + x] = lut[1][p[1] as usize];
                        r[o + x] = lut[2][p[0] as usize];
                    }
                }
            });
        }
    });
    (out, scale)
}

/// Line quads in image pixels with their scores, in reading order.
/// `prob` is the `h` x `w` probability map; `img_w`, `img_h` the image size.
pub fn postprocess(
    prob: &[f32],
    w: usize,
    h: usize,
    scale: f32,
    img_w: u32,
    img_h: u32,
    p: &DbParams,
) -> Vec<(Quad, f32)> {
    let mut boxes = Vec::new();
    let joined;
    let prob = if p.join > 0 {
        joined = joined_rows(prob, w, p.join, p.thresh);
        &joined
    } else {
        prob
    };
    for region in regions(prob, w, h, p.thresh)
        .into_iter()
        .take(p.max_candidates)
    {
        let Some(r) = geom::min_area_rect(&region) else {
            continue;
        };
        if r.short_side() < p.min_size {
            continue;
        }
        let quad = geom::reading_order(r.corners());
        let score = box_score(prob, w, h, &quad);
        if score < p.box_thresh {
            continue;
        }
        // Unclip as PaddleOCR does: the distance from the unrounded box, the
        // round-join offset (pyclipper) applied to its corners truncated to
        // whole pixels, then the offset polygon's minimum rectangle. Growing
        // the unrounded box as a rectangle instead put lines up to a
        // detector pixel off phase 1's (2.5 image pixels on a camera photo).
        let perimeter = 2.0 * (r.w + r.h);
        if perimeter == 0.0 {
            continue;
        }
        let truncated: Vec<Pt> = quad.iter().map(|c| [c[0].trunc(), c[1].trunc()]).collect();
        let offset = geom::offset_round(&truncated, r.w * r.h * p.unclip_ratio / perimeter);
        let Some(grown) = geom::min_area_rect(&offset) else {
            continue;
        };
        if grown.short_side() < p.min_size + 2.0 {
            continue;
        }
        let mut q = geom::reading_order(grown.corners());
        for c in &mut q {
            c[0] = (c[0] / scale).clamp(0.0, img_w as f32 - 1.0);
            c[1] = (c[1] / scale).clamp(0.0, img_h as f32 - 1.0);
        }
        boxes.push((q, score));
    }
    boxes.sort_by(|a, b| {
        let ka = ((a.0[0][1] / 10.0).round_ties_even(), a.0[0][0]);
        let kb = ((b.0[0][1] / 10.0).round_ties_even(), b.0[0][0]);
        ka.0.total_cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
    });
    boxes
}

/// Each pixel as the largest within `by` pixels beside it, rows in bands on all
/// cores. Rows without anything above `thresh` stay as they are.
fn joined_rows(prob: &[f32], w: usize, by: usize, thresh: f32) -> Vec<f32> {
    let mut out = prob.to_vec();
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 8);
    let rows = prob.len() / w.max(1);
    let band = rows.div_ceil(threads).max(1) * w;
    std::thread::scope(|s| {
        for (out, src) in out.chunks_mut(band).zip(prob.chunks(band)) {
            s.spawn(move || {
                // Places of what can still be the largest, the largest first.
                let mut best: VecDeque<usize> = VecDeque::new();
                for (out, src) in out.chunks_exact_mut(w).zip(src.chunks_exact(w)) {
                    if src.iter().all(|&p| p <= thresh) {
                        continue;
                    }
                    best.clear();
                    for x in 0..w + by {
                        if x < w {
                            while best.back().is_some_and(|&b| src[b] <= src[x]) {
                                best.pop_back();
                            }
                            best.push_back(x);
                        }
                        let Some(at) = x.checked_sub(by) else {
                            continue;
                        };
                        while best.front().is_some_and(|&b| b + by < at) {
                            best.pop_front();
                        }
                        if let Some(&b) = best.front() {
                            out[at] = src[b];
                        }
                    }
                }
            });
        }
    });
    out
}

/// The probability map thresholded once into bytes (1 above `thresh`),
/// rows in bands on all cores: the regions are then found in a quarter of
/// the memory, and each pixel's probability is read once, not up to nine
/// times.
fn bitmap(prob: &[f32], w: usize, thresh: f32) -> Vec<u8> {
    let mut bits = vec![0u8; prob.len()];
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 8);
    let rows = prob.len() / w.max(1);
    let band = rows.div_ceil(threads).max(1) * w;
    std::thread::scope(|s| {
        for (out, src) in bits.chunks_mut(band).zip(prob.chunks(band)) {
            s.spawn(move || {
                for (b, &p) in out.iter_mut().zip(src) {
                    *b = u8::from(p > thresh);
                }
            });
        }
    });
    bits
}

/// Each 8-connected region above `thresh`, as the two end pixels of every
/// horizontal run in it. The hull of those is the hull of the region's
/// border, so the minimum rectangles are the ones OpenCV's outer contours
/// give. (OpenCV's RETR_LIST also returns hole borders; those are left out.)
///
/// A scanline fill: a run is taken whole, and only the rows above and below
/// it are searched for the next runs. A pixel-by-pixel fill tested and
/// pushed every pixel and kept every border pixel (about 50,000 on a chat
/// screenshot) for the hull to sort.
fn regions(prob: &[f32], w: usize, h: usize, thresh: f32) -> Vec<Vec<Pt>> {
    // 0 off, 1 on, 2 on and taken.
    let mut bits = bitmap(prob, w, thresh);
    let mut out = Vec::new();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    while start < bits.len() {
        // Rows are mostly empty: skip eight off pixels at a time.
        if start % 8 == 0 && start + 8 <= bits.len() && bits[start..start + 8] == [0u8; 8] {
            start += 8;
            continue;
        }
        if bits[start] != 1 {
            start += 1;
            continue;
        }
        let mut ends = Vec::new();
        stack.push((start % w, start / w));
        while let Some((x, y)) = stack.pop() {
            let row = y * w;
            if bits[row + x] != 1 {
                continue;
            }
            let (mut l, mut r) = (x, x);
            while l > 0 && bits[row + l - 1] == 1 {
                l -= 1;
            }
            while r + 1 < w && bits[row + r + 1] == 1 {
                r += 1;
            }
            bits[row + l..=row + r].fill(2);
            ends.push([l as f32, y as f32]);
            if r != l {
                ends.push([r as f32, y as f32]);
            }
            // 8-connected: the next rows' runs that touch [l - 1, r + 1].
            let (lo, hi) = (l.saturating_sub(1), (r + 1).min(w - 1));
            for ny in [y.checked_sub(1), (y + 1 < h).then_some(y + 1)]
                .into_iter()
                .flatten()
            {
                let nrow = ny * w;
                let mut nx = lo;
                while nx <= hi {
                    if bits[nrow + nx] == 1 && (nx == lo || bits[nrow + nx - 1] != 1) {
                        stack.push((nx, ny));
                    }
                    nx += 1;
                }
            }
        }
        out.push(ends);
        start += 1;
    }
    out
}

/// Mean probability inside the box as PaddleOCR's `box_score_fast` takes
/// it, since the model's `box_thresh` was set against that score: the
/// corners truncated to whole pixels, then the pixels OpenCV's `fillPoly`
/// marks (the inside by pixel centres, plus every pixel the edges are drawn
/// through), the mean over them. A centre-in-polygon test alone left out
/// the edges' low-probability pixels and scored thin slanted lines up to
/// 0.05 higher, so lines phase 1 drops were kept.
fn box_score(prob: &[f32], w: usize, h: usize, q: &[Pt; 4]) -> f32 {
    let (y0, span) = fill_spans(q);
    let (mut sum, mut n) = (0f64, 0u64);
    for (r, &(lo, hi)) in span.iter().enumerate() {
        let y = y0 + r;
        if lo > hi || y >= h {
            continue;
        }
        let (lo, hi) = (
            (lo.max(0) as usize).min(w - 1),
            (hi.max(0) as usize).min(w - 1),
        );
        let row = &prob[y * w + lo..=y * w + hi];
        sum += row.iter().map(|&v| v as f64).sum::<f64>();
        n += row.len() as u64;
    }
    if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
}

/// The pixels `cv2.fillPoly` marks for the box truncated to whole pixels:
/// the first row, then each row's first and last column (none when empty).
fn fill_spans(q: &[Pt; 4]) -> (usize, Vec<(i64, i64)>) {
    // astype(np.int32): toward zero; the corners are never negative here.
    let p: [Pt; 4] = q.map(|c| [c[0].max(0.0).trunc(), c[1].max(0.0).trunc()]);
    let (y0, y1) = (
        p.iter().map(|c| c[1]).fold(f32::MAX, f32::min),
        p.iter().map(|c| c[1]).fold(f32::MIN, f32::max),
    );
    let rows = (y1 - y0) as usize + 1;
    let mut span = vec![(i64::MAX, i64::MIN); rows];
    let mut mark = |y: f32, x: f32| {
        let r = y - y0;
        if r >= 0.0 && (r as usize) < rows {
            let s = &mut span[r as usize];
            *s = (s.0.min(x as i64), s.1.max(x as i64));
        }
    };
    let round = |v: f32| (v + 0.5).floor();
    for i in 0..4 {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx.abs() > dy.abs() {
            // A shallow edge is drawn a column at a time.
            let (lo, hi) = (a[0].min(b[0]) as i64, a[0].max(b[0]) as i64);
            for x in lo..=hi {
                let x = x as f32;
                mark(round(a[1] + (x - a[0]) * dy / dx), x);
            }
        } else if dy != 0.0 {
            // A steep edge, a row at a time.
            let (lo, hi) = (a[1].min(b[1]) as i64, a[1].max(b[1]) as i64);
            for y in lo..=hi {
                let y = y as f32;
                mark(y, round(a[0] + (y - a[1]) * dx / dy));
            }
        } else {
            mark(a[1], a[0]);
        }
    }
    for r in 0..rows {
        let y = y0 + r as f32;
        if let Some((xl, xr)) = row_span(&p, y)
            && xl.ceil() <= xr.floor()
        {
            mark(y, xl.ceil());
            mark(y, xr.floor());
        }
    }
    (y0 as usize, span)
}

/// Where row `y` crosses a convex polygon: its leftmost and rightmost x.
fn row_span(p: &[Pt; 4], y: f32) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..4 {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        if (a[1] - y) * (b[1] - y) > 0.0 {
            continue; // the edge is wholly above or below the row
        }
        let xs = if a[1] == b[1] {
            [a[0], b[0]]
        } else {
            [a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]); 2]
        };
        for x in xs {
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

#[cfg(test)]
mod bench {
    //! `DENIAL_OCR_PROB_DIR=<dir of 1216x2688 f32 maps> cargo test --release
    //! det_post_profile -- --nocapture`: where DB post-processing spends.
    use super::*;
    use std::time::Instant;

    /// `DENIAL_OCR_PROB_SCORES=<one f32 map>`: each candidate's centre row
    /// and score, to set beside PaddleOCR's on the same map.
    #[test]
    fn det_scores_dump() {
        let Some(path) = std::env::var_os("DENIAL_OCR_PROB_SCORES") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let prob: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        for r in regions(&prob, 1216, 2688, 0.2)
            .iter()
            .filter_map(|r| geom::min_area_rect(r))
        {
            if r.short_side() >= 3.0 {
                let q = geom::reading_order(r.corners());
                eprintln!(
                    "score y={:.1} sside={:.1} score={:.4} box={:?}",
                    r.centre[1],
                    r.short_side(),
                    box_score(&prob, 1216, 2688, &q),
                    q
                );
            }
        }
    }

    #[test]
    fn det_post_profile() {
        let Some(dir) = std::env::var_os("DENIAL_OCR_PROB_DIR") else {
            return;
        };
        let (w, h) = (1216usize, 2688usize);
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        paths.sort();
        for path in paths {
            let bytes = std::fs::read(&path).unwrap();
            let prob: Vec<f32> = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            assert_eq!(prob.len(), w * h);
            let p = DbParams::default();
            let n = 10;
            let t = Instant::now();
            let mut regs = Vec::new();
            for _ in 0..n {
                regs = regions(&prob, w, h, p.thresh);
            }
            let t_regions = t.elapsed() / n;
            let t = Instant::now();
            let mut rects = Vec::new();
            for _ in 0..n {
                rects = regs
                    .iter()
                    .filter_map(|r| geom::min_area_rect(r))
                    .collect::<Vec<_>>();
            }
            let t_rects = t.elapsed() / n;
            let t = Instant::now();
            for _ in 0..n {
                for r in rects.iter().filter(|r| r.short_side() >= p.min_size) {
                    std::hint::black_box(box_score(&prob, w, h, &geom::reading_order(r.corners())));
                }
            }
            let t_scores = t.elapsed() / n;
            let t = Instant::now();
            let mut boxes = Vec::new();
            for _ in 0..n {
                boxes = postprocess(&prob, w, h, 1.0, w as u32, h as u32, &p);
            }
            let t_all = t.elapsed() / n;
            let points: usize = regs.iter().map(Vec::len).sum();
            eprintln!(
                "{}: regions {} ({} border points) {:?}, rects {:?}, scores {:?}, all {:?}, boxes {}",
                path.file_name().unwrap().to_string_lossy(),
                regs.len(),
                points,
                t_regions,
                t_rects,
                t_scores,
                t_all,
                boxes.len()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preprocess_is_bgr_normalised_and_zero_padded() {
        let mut img = RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255])); // red
        let (t, scale) = preprocess(&img, 2, 2);
        assert_eq!(scale, 1.0);
        // B plane at (0, 0): blue is 0.
        assert!((t[0] - (0.0 - MEAN[0]) / STD[0]).abs() < 1e-6);
        // R plane at (0, 0): red is 1.
        assert!((t[2 * 4] - (1.0 - MEAN[2]) / STD[2]).abs() < 1e-6);
        // Padding row stays 0.
        assert_eq!(t[2], 0.0);
    }

    /// The rows OpenCV 4.13's fillPoly marked for a slanted line of the
    /// phase 1 camera photo (det space), set beside ours.
    #[test]
    fn fill_matches_opencv_on_a_slanted_box() {
        let q = [
            [257.8, 1188.4],
            [787.9, 1149.9],
            [788.6, 1159.7],
            [258.5, 1198.1],
        ];
        let (y0, span) = fill_spans(&q);
        assert_eq!(y0, 1149);
        let at = |y: usize| span[y - y0];
        for (y, want) in [
            (1149, (781, 787)),
            (1150, (767, 787)),
            (1155, (699, 788)),
            (1159, (645, 788)),
            (1160, (631, 781)),
            (1174, (441, 590)),
            (1186, (278, 427)),
        ] {
            assert_eq!(at(y), want, "row {y}");
        }
    }

    #[test]
    fn one_text_blob_gives_one_grown_box() {
        let (w, h) = (100, 40);
        let mut prob = vec![0f32; w * h];
        for y in 15..25 {
            for x in 20..80 {
                prob[y * w + x] = 0.9;
            }
        }
        let tight = DbParams {
            join: 0,
            ..DbParams::default()
        };
        let boxes = postprocess(&prob, w, h, 0.5, 200, 80, &tight);
        assert_eq!(boxes.len(), 1);
        let (q, score) = boxes[0];
        assert!(score > 0.85);
        // Grown by area * 1.4 / perimeter = 59 * 9 * 1.4 / 136 = 5.47 px from
        // the whole-pixel corners, the offset's points rounded as pyclipper's
        // (20 - 5.47 -> 15, 79 + 5.47 -> 84 ...), then doubled back to image
        // pixels.
        assert_eq!(
            q,
            [[30.0, 20.0], [168.0, 20.0], [168.0, 58.0], [30.0, 58.0]]
        );
    }

    #[test]
    fn rows_are_joined_and_nothing_moves_up_or_down() {
        let (w, h) = (12, 3);
        let mut prob = vec![0f32; w * h];
        prob[w + 3] = 0.9;
        prob[w + 8] = 0.5;
        let out = joined_rows(&prob, w, 2, 0.2);
        let mut want = vec![0f32; w * h];
        want[w + 1..=w + 5].fill(0.9);
        want[w + 6..=w + 10].fill(0.5);
        assert_eq!(out, want);
        // Three faint pieces, 6 pixels apart, are one line.
        let (w, h) = (120, 40);
        let mut prob = vec![0f32; w * h];
        for x0 in [20, 40, 60] {
            for y in 15..25 {
                prob[y * w + x0..y * w + x0 + 14].fill(0.9);
            }
        }
        let boxes = |join| {
            let p = DbParams {
                join,
                ..DbParams::default()
            };
            postprocess(&prob, w, h, 1.0, 120, 40, &p).len()
        };
        assert_eq!((boxes(0), boxes(4)), (3, 1));
    }

    #[test]
    fn faint_and_tiny_regions_are_dropped_and_rows_read_in_order() {
        let (w, h) = (100, 60);
        let mut prob = vec![0f32; w * h];
        let mut fill = |x0: usize, x1: usize, y0: usize, y1: usize, v: f32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    prob[y * w + x] = v;
                }
            }
        };
        fill(60, 90, 5, 12, 0.9); // right, top row
        fill(5, 30, 6, 13, 0.9); // left, same row
        fill(5, 40, 40, 48, 0.3); // faint: under box_thresh
        fill(50, 52, 40, 42, 0.9); // tiny
        let apart = DbParams {
            join: 0,
            ..DbParams::default()
        };
        let boxes = postprocess(&prob, w, h, 1.0, 100, 60, &apart);
        assert_eq!(boxes.len(), 2);
        assert!(boxes[0].0[0][0] < boxes[1].0[0][0]);
    }
}
