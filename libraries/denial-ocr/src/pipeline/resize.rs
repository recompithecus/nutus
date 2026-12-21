//! Resampling as OpenCV does it for PaddleOCR: `INTER_AREA` to shrink the
//! detector's input, `INTER_LINEAR` (half-pixel centres, edges clamped) for
//! recogniser crops. RGBA in, RGBA out; alpha is carried but unused.

use image::{Rgba, RgbaImage};

/// Shrinks by averaging the source area under each output pixel (partial
/// pixels weighted). Growing falls back to bilinear, as OpenCV does.
pub fn area(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    if w >= src.width() || h >= src.height() {
        return bilinear(src, w, h);
    }
    let (sw, sh) = (
        src.width() as f64 / w as f64,
        src.height() as f64 / h as f64,
    );
    let spans = |n: u32, s: f64, limit: u32| -> Vec<Vec<(u32, f64)>> {
        (0..n)
            .map(|o| {
                let (a, b) = (o as f64 * s, (o as f64 + 1.0) * s);
                let mut v = Vec::new();
                let mut i = a.floor() as u32;
                while (i as f64) < b && i < limit {
                    let wgt = (b.min(i as f64 + 1.0) - a.max(i as f64)).max(0.0);
                    if wgt > 0.0 {
                        v.push((i, wgt));
                    }
                    i += 1;
                }
                v
            })
            .collect()
    };
    let xs = spans(w, sw, src.width());
    let ys = spans(h, sh, src.height());
    let mut out = RgbaImage::new(w, h);
    for (oy, yrow) in ys.iter().enumerate() {
        for (ox, xcol) in xs.iter().enumerate() {
            let mut acc = [0f64; 4];
            let mut total = 0f64;
            for &(sy, wy) in yrow {
                for &(sx, wx) in xcol {
                    let p = src.get_pixel(sx, sy).0;
                    let k = wx * wy;
                    for c in 0..4 {
                        acc[c] += p[c] as f64 * k;
                    }
                    total += k;
                }
            }
            let px = acc.map(|v| (v / total).round().clamp(0.0, 255.0) as u8);
            out.put_pixel(ox as u32, oy as u32, Rgba(px));
        }
    }
    out
}

/// Bilinear with half-pixel centres and clamped edges (OpenCV INTER_LINEAR).
pub fn bilinear(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = (src.width(), src.height());
    let (fx, fy) = (sw as f32 / w as f32, sh as f32 / h as f32);
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        let sy = ((y as f32 + 0.5) * fy - 0.5).max(0.0);
        let y0 = (sy.floor() as u32).min(sh - 1);
        let y1 = (y0 + 1).min(sh - 1);
        let ty = sy - y0 as f32;
        for x in 0..w {
            let sx = ((x as f32 + 0.5) * fx - 0.5).max(0.0);
            let x0 = (sx.floor() as u32).min(sw - 1);
            let x1 = (x0 + 1).min(sw - 1);
            let tx = sx - x0 as f32;
            let (a, b, c, d) = (
                src.get_pixel(x0, y0).0,
                src.get_pixel(x1, y0).0,
                src.get_pixel(x0, y1).0,
                src.get_pixel(x1, y1).0,
            );
            let mut px = [0u8; 4];
            for i in 0..4 {
                let top = a[i] as f32 * (1.0 - tx) + b[i] as f32 * tx;
                let bot = c[i] as f32 * (1.0 - tx) + d[i] as f32 * tx;
                px[i] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
            }
            out.put_pixel(x, y, Rgba(px));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DENIAL_OCR_RESIZE_PAIR=source:reference.png` (the reference made by
    /// cv2.resize(..., INTER_AREA) to the reference's size): how far `area` is.
    #[test]
    fn area_matches_reference() {
        let Some(pair) = std::env::var("DENIAL_OCR_RESIZE_PAIR").ok() else {
            return;
        };
        let (a, b) = pair.split_once(':').unwrap();
        let (src, want) = (
            image::open(a).unwrap().to_rgba8(),
            image::open(b).unwrap().to_rgba8(),
        );
        let got = area(&src, want.width(), want.height());
        let (mut sum, mut max, mut over) = (0u64, 0u8, 0u64);
        for (p, q) in got.pixels().zip(want.pixels()) {
            for c in 0..3 {
                let d = p.0[c].abs_diff(q.0[c]);
                sum += d as u64;
                max = max.max(d);
                over += u64::from(d > 2);
            }
        }
        let n = (want.width() * want.height() * 3) as f64;
        eprintln!(
            "area: mean |diff| {:.3}, max {max}, share over 2: {:.5}",
            sum as f64 / n,
            over as f64 / n
        );
    }

    #[test]
    fn area_halving_averages_blocks() {
        let mut img = RgbaImage::new(4, 2);
        for x in 0..4 {
            for y in 0..2 {
                let v = if x < 2 { 0 } else { 200 };
                img.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        img.put_pixel(0, 0, Rgba([100, 100, 100, 255]));
        let out = area(&img, 2, 1);
        assert_eq!(out.get_pixel(0, 0).0[0], 25);
        assert_eq!(out.get_pixel(1, 0).0[0], 200);
    }

    #[test]
    fn bilinear_keeps_a_flat_image_flat_and_interpolates() {
        let mut img = RgbaImage::new(2, 1);
        img.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        img.put_pixel(1, 0, Rgba([100, 0, 0, 255]));
        let out = bilinear(&img, 4, 1);
        let row: Vec<u8> = (0..4).map(|x| out.get_pixel(x, 0).0[0]).collect();
        assert_eq!(row, [0, 25, 75, 100]);
    }
}
