//! The detector's side: fitting the image into its fixed input, and DB
//! post-processing of the probability map into line quads (PaddleOCR's
//! `DBPostProcess`, quad mode; the phase 1 `ocr_pipeline.py` port).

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
    pub min_size: f32,
    pub max_candidates: usize,
}

impl Default for DbParams {
    fn default() -> Self {
        Self {
            thresh: 0.2,
            box_thresh: 0.45,
            unclip_ratio: 1.4,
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
        // Unclip: the polygon offset of a rectangle by d, then its minimum
        // rectangle, is the rectangle grown by d on each side.
        let perimeter = 2.0 * (r.w + r.h);
        if perimeter == 0.0 {
            continue;
        }
        let grown = r.grown(r.w * r.h * p.unclip_ratio / perimeter);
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

/// The boundary pixels of each 8-connected region above `thresh`: the hull
/// of a region's outer border is the hull of all its pixels, so the outer
/// contours OpenCV would find give the same rectangles. (OpenCV's RETR_LIST
/// also returns hole borders; those are left out here.)
fn regions(prob: &[f32], w: usize, h: usize, thresh: f32) -> Vec<Vec<Pt>> {
    let on = |x: usize, y: usize| prob[y * w + x] > thresh;
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for y0 in 0..h {
        for x0 in 0..w {
            if seen[y0 * w + x0] || !on(x0, y0) {
                continue;
            }
            seen[y0 * w + x0] = true;
            stack.push((x0, y0));
            let mut border = Vec::new();
            while let Some((x, y)) = stack.pop() {
                let edge = x == 0
                    || y == 0
                    || x + 1 == w
                    || y + 1 == h
                    || !on(x - 1, y)
                    || !on(x + 1, y)
                    || !on(x, y - 1)
                    || !on(x, y + 1);
                if edge {
                    border.push([x as f32, y as f32]);
                }
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let (nx, ny) = (nx as usize, ny as usize);
                        if !seen[ny * w + nx] && on(nx, ny) {
                            seen[ny * w + nx] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
            }
            out.push(border);
        }
    }
    out
}

/// Mean probability of the pixels inside the quad.
fn box_score(prob: &[f32], w: usize, h: usize, q: &[Pt; 4]) -> f32 {
    let clampi = |v: f32, hi: usize| (v.max(0.0) as usize).min(hi - 1);
    let x0 = clampi(q.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor(), w);
    let x1 = clampi(q.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil(), w);
    let y0 = clampi(q.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor(), h);
    let y1 = clampi(q.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil(), h);
    let (mut sum, mut n) = (0f64, 0u32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if geom::in_convex_quad(q, [x as f32, y as f32]) {
                sum += prob[y * w + x] as f64;
                n += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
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

    #[test]
    fn one_text_blob_gives_one_grown_box() {
        let (w, h) = (100, 40);
        let mut prob = vec![0f32; w * h];
        for y in 15..25 {
            for x in 20..80 {
                prob[y * w + x] = 0.9;
            }
        }
        let boxes = postprocess(&prob, w, h, 0.5, 200, 80, &DbParams::default());
        assert_eq!(boxes.len(), 1);
        let (q, score) = boxes[0];
        assert!(score > 0.85);
        // Grown by area * 1.4 / perimeter = 59 * 9 * 1.4 / 136 = 5.47 px, then
        // doubled back to image pixels.
        assert!((q[0][0] - (20.0 - 5.47) * 2.0).abs() < 0.2, "{q:?}");
        assert!((q[2][1] - (24.0 + 5.47) * 2.0).abs() < 0.2, "{q:?}");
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
        let boxes = postprocess(&prob, w, h, 1.0, 100, 60, &DbParams::default());
        assert_eq!(boxes.len(), 2);
        assert!(boxes[0].0[0][0] < boxes[1].0[0][0]);
    }
}
