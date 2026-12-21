//! A line's crop as OpenCV's `warpPerspective` makes it in PaddleOCR's
//! `get_rotate_crop_image`: the homography from the output rectangle to the
//! quad, bicubic sampling (Keys, a = -0.75) with OpenCV's 1/32 steps for the
//! sub-pixel offset, and edges replicated. The recogniser was trained on
//! crops made this way; bilinear crops read a few characters differently on
//! a camera photo's small, dense text.

use image::{Rgba, RgbaImage};

use super::geom::Pt;

/// OpenCV's INTER_TAB_SIZE: sub-pixel offsets are taken in 32 steps.
const TAB: f32 = 32.0;
const A: f32 = -0.75;

/// The homography taking (0,0), (w,0), (w,h), (0,h) to the quad's corners.
pub fn homography(q: &[Pt; 4], w: f32, h: f32) -> [f32; 9] {
    let dst = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    // a·[x y 1] / g·[x y 1] = X, rows for X and Y per point; 8 unknowns.
    let mut m = [[0f64; 9]; 8];
    for i in 0..4 {
        let ([x, y], [u, v]) = (
            [dst[i][0] as f64, dst[i][1] as f64],
            [q[i][0] as f64, q[i][1] as f64],
        );
        m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u, u];
        m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v, v];
    }
    // Gaussian elimination with partial pivoting.
    for c in 0..8 {
        let p = (c..8)
            .max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))
            .unwrap_or(c);
        m.swap(c, p);
        let d = m[c][c];
        if d.abs() < 1e-12 {
            continue;
        }
        let pivot = m[c];
        for (r, row) in m.iter_mut().enumerate() {
            if r != c {
                let f = row[c] / d;
                for (x, p) in row.iter_mut().zip(pivot.iter()).skip(c) {
                    *x -= f * p;
                }
            }
        }
    }
    let s = |i: usize| {
        if m[i][i].abs() < 1e-12 {
            0.0
        } else {
            (m[i][8] / m[i][i]) as f32
        }
    };
    [s(0), s(1), s(2), s(3), s(4), s(5), s(6), s(7), 1.0]
}

fn weights(t: f32) -> [f32; 4] {
    let k = |x: f32| {
        let x = x.abs();
        if x <= 1.0 {
            ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0
        } else if x < 2.0 {
            ((A * x - 5.0 * A) * x + 8.0 * A) * x - 4.0 * A
        } else {
            0.0
        }
    };
    [k(t + 1.0), k(t), k(1.0 - t), k(2.0 - t)]
}

/// The `w` x `h` image of the quad, as warpPerspective with INTER_CUBIC and
/// BORDER_REPLICATE gives it.
pub fn perspective(img: &RgbaImage, q: &[Pt; 4], w: u32, h: u32) -> RgbaImage {
    let hm = homography(q, w as f32, h as f32);
    let (iw, ih) = (img.width() as i64, img.height() as i64);
    let raw = img.as_raw();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            let d = hm[6] * xf + hm[7] * yf + hm[8];
            let (sx, sy) = (
                (hm[0] * xf + hm[1] * yf + hm[2]) / d,
                (hm[3] * xf + hm[4] * yf + hm[5]) / d,
            );
            let (fx, fy) = ((sx * TAB).round() / TAB, (sy * TAB).round() / TAB);
            let (x0, y0) = (fx.floor(), fy.floor());
            let (wx, wy) = (weights(fx - x0), weights(fy - y0));
            let mut acc = [0f32; 4];
            for (j, wyj) in wy.iter().enumerate() {
                let yy = (y0 as i64 - 1 + j as i64).clamp(0, ih - 1) as usize;
                for (i, wxi) in wx.iter().enumerate() {
                    let xx = (x0 as i64 - 1 + i as i64).clamp(0, iw - 1) as usize;
                    let p = &raw[(yy * iw as usize + xx) * 4..][..4];
                    let k = wxi * wyj;
                    for c in 0..4 {
                        acc[c] += p[c] as f32 * k;
                    }
                }
            }
            out.put_pixel(x, y, Rgba(acc.map(|v| v.round().clamp(0.0, 255.0) as u8)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_homography_maps_the_corners() {
        let q = [[10.0, 20.0], [110.0, 25.0], [108.0, 55.0], [8.0, 50.0]];
        let h = homography(&q, 100.0, 30.0);
        for (d, want) in [[0.0, 0.0], [100.0, 0.0], [100.0, 30.0], [0.0, 30.0]]
            .iter()
            .zip(q)
        {
            let z = h[6] * d[0] + h[7] * d[1] + h[8];
            let got = [
                (h[0] * d[0] + h[1] * d[1] + h[2]) / z,
                (h[3] * d[0] + h[4] * d[1] + h[5]) / z,
            ];
            assert!(
                (got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3,
                "{got:?} vs {want:?}"
            );
        }
    }

    #[test]
    fn cubic_weights_sum_to_one_and_a_flat_image_stays_flat() {
        for t in [0.0, 0.25, 0.5, 0.97] {
            assert!((weights(t).iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
        let img = RgbaImage::from_pixel(50, 20, Rgba([90, 120, 200, 255]));
        let out = perspective(
            &img,
            &[[3.3, 2.1], [40.7, 4.0], [40.0, 15.5], [3.0, 13.2]],
            37,
            11,
        );
        assert!(out.pixels().all(|p| p.0 == [90, 120, 200, 255]));
    }
}
