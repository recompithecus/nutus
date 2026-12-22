//! Redaction of the image's own pixels: pixelate (true cell averages) and
//! blur (a Gaussian as three box blurs). What these return replaces the
//! original pixels in the saved file, so none of them survives.

use image::RgbaImage;

/// Pixelate cells for Light, Medium and Strong, capture lp.
pub const PIXEL_CELLS: [f32; 3] = [6.0, 10.0, 16.0];
/// Blur radii for Light, Medium and Strong, capture lp.
pub const BLUR_RADII: [f32; 3] = [4.0, 8.0, 16.0];

/// The cell size in image px: the strength's cell, but at least three cells
/// across the rectangle's short side, and never under 2 px.
pub fn cell_for(strength: usize, px_per_lp: f32, short_side: f32) -> u32 {
    let cell = PIXEL_CELLS[strength.min(2)] * px_per_lp;
    cell.min(short_side / 3.0).max(2.0).round() as u32
}

/// The blur's standard deviation in image px.
pub fn sigma_for(strength: usize, px_per_lp: f32) -> f32 {
    // A blur of the radius and a second of 0.6 of it, as the mock-up drew.
    BLUR_RADII[strength.min(2)] * px_per_lp * (1.0f32 + 0.36).sqrt()
}

/// The whole pixels the rectangle (`x`, `y`, `w`, `h`, image px, `w` and
/// `h` not negative) touches, inside `0..width` × `0..height`: x, y, width,
/// height. None when it touches none.
pub fn whole_pixels((x, y, w, h): (f32, f32, f32, f32), width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = x.floor().max(0.0) as i64;
    let y0 = y.floor().max(0.0) as i64;
    let x1 = ((x + w).ceil() as i64).min(width as i64);
    let y1 = ((y + h).ceil() as i64).min(height as i64);
    (x1 > x0 && y1 > y0).then(|| (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
}

/// The `w` × `h` pixels at (`x`, `y`) of `src`, as cells of `cell` px
/// filled with their average, aligned to the region's corner.
pub fn pixelate(src: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32), cell: u32) -> RgbaImage {
    let cell = cell.max(1);
    let mut out = RgbaImage::new(w, h);
    for cy in (0..h).step_by(cell as usize) {
        for cx in (0..w).step_by(cell as usize) {
            let (cw, ch) = (cell.min(w - cx), cell.min(h - cy));
            let mut sum = [0u64; 4];
            for j in 0..ch {
                for i in 0..cw {
                    let pixel = src.get_pixel(x + cx + i, y + cy + j).0;
                    for (total, value) in sum.iter_mut().zip(pixel) {
                        *total += value as u64;
                    }
                }
            }
            let n = (cw * ch) as u64;
            let average = image::Rgba(sum.map(|total| ((total + n / 2) / n) as u8));
            for j in 0..ch {
                for i in 0..cw {
                    out.put_pixel(cx + i, cy + j, average);
                }
            }
        }
    }
    out
}

/// The pixelated pixels of `pixels` (x, y, w, h) of `base` at `strength`:
/// the cell Markup's Redact draws.
pub fn pixelate_patch(base: &RgbaImage, pixels: (u32, u32, u32, u32), strength: usize, px_per_lp: f32) -> RgbaImage {
    let cell = cell_for(strength, px_per_lp, pixels.2.min(pixels.3) as f32);
    pixelate(base, pixels, cell)
}

/// The strength a find is hidden at: Medium, as Markup's Redact tool starts.
pub const DEFAULT_STRENGTH: usize = 1;

/// `base` with every box (x, y, w, h, image px) pixelated at
/// `DEFAULT_STRENGTH`, each from the original pixels and laid down in
/// order, as Markup's raster draws Redact marks. What `denial-redact hide`
/// writes and what its preview shows.
pub fn hide_boxes(base: &RgbaImage, boxes: &[(f32, f32, f32, f32)], px_per_lp: f32) -> RgbaImage {
    let mut out = base.clone();
    for b in boxes {
        let Some(px) = whole_pixels(*b, base.width(), base.height()) else {
            continue;
        };
        let patch = pixelate_patch(base, px, DEFAULT_STRENGTH, px_per_lp);
        image::imageops::replace(&mut out, &patch, px.0 as i64, px.1 as i64);
    }
    out
}

/// The `w` × `h` pixels at (`x`, `y`) of `src` blurred with standard
/// deviation `sigma`, reading the pixels around the region so its edges blur
/// into their surroundings.
pub fn blur(src: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32), sigma: f32) -> RgbaImage {
    let margin = (sigma * 3.0).ceil() as u32;
    let sx = x.saturating_sub(margin);
    let sy = y.saturating_sub(margin);
    let ex = (x + w + margin).min(src.width());
    let ey = (y + h + margin).min(src.height());
    let mut area = image::imageops::crop_imm(src, sx, sy, ex - sx, ey - sy).to_image();
    let (aw, ah) = area.dimensions();
    gaussian(&mut area, aw as usize, ah as usize, sigma);
    image::imageops::crop_imm(&area, x - sx, y - sy, w, h).to_image()
}

/// Blurs RGBA pixels in place, a Gaussian of `sigma` as three box blurs.
/// Premultiplied pixels stay premultiplied.
pub fn gaussian(pixels: &mut [u8], width: usize, height: usize, sigma: f32) {
    if sigma < 0.5 || width == 0 || height == 0 {
        return;
    }
    let mut scratch = vec![0u8; pixels.len()];
    for radius in box_radii(sigma) {
        box_pass(pixels, &mut scratch, width, height, radius, true);
        box_pass(&scratch, pixels, width, height, radius, false);
    }
}

/// Three box radii whose blurs together approach a Gaussian of `sigma`.
fn box_radii(sigma: f32) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut lower = ideal.floor() as i32;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let lower = lower.max(1);
    let upper = lower + 2;
    let lf = lower as f32;
    let m = ((12.0 * sigma * sigma - n * lf * lf - 4.0 * n * lf - 3.0 * n) / (-4.0 * lf - 4.0)).round() as i32;
    let mut radii = [0; 3];
    for (index, radius) in radii.iter_mut().enumerate() {
        let size = if (index as i32) < m { lower } else { upper };
        *radius = ((size - 1) / 2).max(0) as usize;
    }
    radii
}

/// One box blur of `radius` along rows (`horizontal`) or columns, from
/// `src` into `dst`; the edge pixels extend past the edge.
fn box_pass(src: &[u8], dst: &mut [u8], width: usize, height: usize, radius: usize, horizontal: bool) {
    let (lines, length) = if horizontal { (height, width) } else { (width, height) };
    let at = |line: usize, i: usize| if horizontal { (line * width + i) * 4 } else { (i * width + line) * 4 };
    let span = (2 * radius + 1) as u32;
    for line in 0..lines {
        for channel in 0..4 {
            let value = |i: isize| src[at(line, i.clamp(0, length as isize - 1) as usize) + channel] as u32;
            let mut sum: u32 = (-(radius as isize)..=radius as isize).map(value).sum();
            for i in 0..length {
                dst[at(line, i) + channel] = ((sum + span / 2) / span) as u8;
                sum += value(i as isize + radius as isize + 1);
                sum -= value(i as isize - radius as isize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 12 × 6 image of stripes: every pixel differs from its neighbour.
    fn stripes() -> RgbaImage {
        RgbaImage::from_fn(12, 6, |x, y| image::Rgba([(x * 20) as u8, (y * 40) as u8, if x % 2 == 0 { 255 } else { 0 }, 255]))
    }

    #[test]
    fn pixelate_fills_each_cell_with_its_average() {
        let src = stripes();
        let out = pixelate(&src, (0, 0, 12, 6), 3);
        // The first cell: x 0..3 and y 0..3.
        let first = out.get_pixel(0, 0).0;
        assert_eq!(first, [20, 40, 170, 255]);
        assert!((0..3).all(|x| (0..3).all(|y| out.get_pixel(x, y).0 == first)));
        assert_ne!(out.get_pixel(3, 0).0, first);
    }

    #[test]
    fn no_original_pixel_survives_a_pixelate() {
        let src = stripes();
        let out = pixelate(&src, (2, 1, 9, 4), 3);
        let originals: Vec<_> = (2..11).flat_map(|x| (1..5).map(move |y| (x, y))).collect();
        let same = originals.iter().filter(|(x, y)| out.get_pixel(x - 2, y - 1) == src.get_pixel(*x, *y)).count();
        assert_eq!(same, 0);
    }

    #[test]
    fn cells_keep_three_across_the_short_side() {
        assert_eq!(cell_for(1, 3.0, 1000.0), 30);
        assert_eq!(cell_for(2, 3.0, 30.0), 10);
        assert_eq!(cell_for(0, 1.0, 3.0), 2);
    }

    #[test]
    fn blur_smooths_stripes_and_keeps_flat_areas() {
        let flat = RgbaImage::from_pixel(20, 20, image::Rgba([90, 90, 90, 255]));
        assert_eq!(blur(&flat, (5, 5, 10, 10), 3.0), RgbaImage::from_pixel(10, 10, image::Rgba([90, 90, 90, 255])));
        let src = stripes();
        let out = blur(&src, (0, 0, 12, 6), 2.0);
        let blue: Vec<u8> = (0..12).map(|x| out.get_pixel(x, 3).0[2]).collect();
        assert!(blue.iter().all(|&b| (60..=195).contains(&b)), "{blue:?}");
    }

    #[test]
    fn hide_boxes_changes_only_the_boxes_from_the_original() {
        let src = stripes();
        let out = hide_boxes(&src, &[(1.5, 0.0, 4.0, 3.0), (100.0, 100.0, 5.0, 5.0)], 1.0);
        let px = whole_pixels((1.5, 0.0, 4.0, 3.0), 12, 6).unwrap();
        assert_eq!(px, (1, 0, 5, 3));
        let patch = pixelate_patch(&src, px, DEFAULT_STRENGTH, 1.0);
        for y in 0..6 {
            for x in 0..12 {
                let inside = (1..6).contains(&x) && y < 3;
                let want = if inside { patch.get_pixel(x - 1, y) } else { src.get_pixel(x, y) };
                assert_eq!(out.get_pixel(x, y), want, "at {x},{y}");
            }
        }
        assert_eq!(whole_pixels((-3.0, -3.0, 2.0, 2.0), 12, 6), None);
    }

    #[test]
    fn box_radii_grow_with_sigma() {
        assert_eq!(box_radii(1.0), [0, 0, 1]);
        assert_eq!(box_radii(10.0), [9, 9, 10]);
    }
}
