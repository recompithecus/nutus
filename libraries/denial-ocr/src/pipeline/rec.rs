//! The recogniser's side: upright crops of each line, fixed-width inputs,
//! greedy CTC decoding and word quads from the CTC time steps.

use image::RgbaImage;

use super::geom::{Pt, dist};
use super::resize;
use crate::page::{Quad, Word};

/// The recogniser's input height.
pub const REC_H: usize = 48;

/// One line's crop, upright.
pub struct Crop {
    pub img: RgbaImage,
    /// The line was taller than wide and was turned a quarter left.
    pub rotated: bool,
}

/// Warps the quad to an upright rectangle (PaddleOCR's rotate crop: a
/// perspective warp, bicubic, edges replicated; see `warp`).
pub fn crop_quad(img: &RgbaImage, q: &Quad) -> Crop {
    let (w, h) = crop_size(q);
    let out = super::warp::perspective(img, q, w, h);
    if h as f32 / w as f32 >= 1.5 {
        // np.rot90: a quarter turn counter-clockwise.
        Crop {
            img: image::imageops::rotate270(&out),
            rotated: true,
        }
    } else {
        Crop {
            img: out,
            rotated: false,
        }
    }
}

/// The crop's size before any turn: the quad's longer opposite sides.
pub fn crop_size(q: &Quad) -> (u32, u32) {
    let w = dist(q[0], q[1]).max(dist(q[2], q[3])) as u32;
    let h = dist(q[0], q[3]).max(dist(q[1], q[2])) as u32;
    (w.max(1), h.max(1))
}

/// The bucket a line's crop goes to, from its quad alone, so batches can be
/// planned before any pixel is copied: the same choice as `pick_bucket` on
/// the crop `crop_quad` makes.
pub fn bucket_for(q: &Quad, buckets: &[usize]) -> usize {
    let (w, h) = crop_size(q);
    let (w, h) = if h as f32 / w as f32 >= 1.5 {
        (h, w)
    } else {
        (w, h)
    };
    let need = REC_H as f32 * w as f32 / h as f32;
    buckets
        .iter()
        .copied()
        .find(|&b| need <= b as f32)
        .unwrap_or(*buckets.last().expect("no buckets"))
}

/// The narrowest bucket that holds the crop at height 48, else the widest.
pub fn pick_bucket(crop: &RgbaImage, buckets: &[usize]) -> usize {
    let need = REC_H as f32 * crop.width() as f32 / crop.height() as f32;
    buckets
        .iter()
        .copied()
        .find(|&b| need <= b as f32)
        .unwrap_or(*buckets.last().expect("no buckets"))
}

/// Writes one crop into `out` (3 x 48 x `width`, CHW, BGR): height 48,
/// width from the aspect up to `width`, values (x/255 - 0.5)/0.5, the rest
/// of the width 0. Returns the width used.
pub fn preprocess_into(crop: &RgbaImage, width: usize, out: &mut [f32]) -> usize {
    let (w, h) = (crop.width() as f32, crop.height() as f32);
    let nw = ((REC_H as f32 * w / h).ceil() as usize).clamp(1, width);
    let r = resize::bilinear(crop, nw as u32, REC_H as u32);
    let plane = REC_H * width;
    out[..3 * plane].fill(0.0);
    for (x, y, p) in r.enumerate_pixels() {
        let i = y as usize * width + x as usize;
        for c in 0..3 {
            out[c * plane + i] = (p.0[2 - c] as f32 / 255.0 - 0.5) / 0.5;
        }
    }
    nw
}

/// One decoded line: characters, the time step of each, and their scores.
#[derive(Debug, Default, PartialEq)]
pub struct Decoded {
    pub chars: Vec<String>,
    pub steps: Vec<usize>,
    pub scores: Vec<f32>,
}

impl Decoded {
    pub fn text(&self) -> String {
        self.chars.concat()
    }
    pub fn score(&self) -> f32 {
        if self.scores.is_empty() {
            0.0
        } else {
            self.scores.iter().sum::<f32>() / self.scores.len() as f32
        }
    }
}

/// Greedy CTC over per-step argmax and max: drops blanks (class 0) and
/// repeats, keeps each character's step for word boxes.
pub fn ctc_decode(idx: &[i64], conf: &[f32], classes: &[String]) -> Decoded {
    let mut d = Decoded::default();
    let mut prev = -1i64;
    for (t, (&i, &c)) in idx.iter().zip(conf).enumerate() {
        if i != prev && i != 0 {
            d.chars
                .push(classes.get(i as usize).cloned().unwrap_or_default());
            d.steps.push(t);
            d.scores.push(c);
        }
        prev = i;
    }
    d
}

/// Words split on spaces, each mapped from its time span back onto the line
/// quad. Step t covers x in [t, t+1) * width / steps of the padded input;
/// the text fills [0, used). Vertical lines give no words.
pub fn words(
    d: &Decoded,
    steps: usize,
    used: usize,
    width: usize,
    q: &Quad,
    rotated: bool,
) -> Vec<Word> {
    if rotated || used == 0 {
        return Vec::new();
    }
    let stride = width as f32 / steps as f32;
    // Words, and after each one the time step of the space that ended it.
    let mut groups: Vec<Vec<(&str, usize)>> = Vec::new();
    let mut spaces: Vec<usize> = Vec::new();
    let mut cur = Vec::new();
    for (ch, &t) in d.chars.iter().zip(&d.steps) {
        if ch == " " {
            if !cur.is_empty() {
                groups.push(std::mem::take(&mut cur));
                spaces.push(t);
            } else if let Some(last) = spaces.last_mut() {
                *last = t;
            }
        } else {
            cur.push((ch.as_str(), t));
        }
    }
    if !cur.is_empty() {
        groups.push(cur);
    }
    // A word runs from the space before it to the space after it (the
    // middle of each space's step), the first from the line's start and
    // the last to the end of its text. A character's step marks where the
    // model saw it, often its start or middle: ending a word 1.5 steps past
    // its last character's step left a wide last letter (the "m" of
    // ".com") outside the box.
    let n = groups.len();
    let bound = |k: usize| (spaces[k] as f32 + 0.5) * stride;
    let lerp = |a: Pt, b: Pt, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let round1 = |p: Pt| [(p[0] * 10.0).round() / 10.0, (p[1] * 10.0).round() / 10.0];
    groups
        .into_iter()
        .enumerate()
        .map(|(k, g)| {
            let x0 = if k == 0 {
                0.0
            } else {
                bound(k - 1).min(used as f32)
            };
            let x1 = if k + 1 == n {
                used as f32
            } else {
                bound(k).min(used as f32)
            };
            let (u0, u1) = (x0 / used as f32, (x1 / used as f32).min(1.0));
            let quad = [
                round1(lerp(q[0], q[1], u0)),
                round1(lerp(q[0], q[1], u1)),
                round1(lerp(q[3], q[2], u1)),
                round1(lerp(q[3], q[2], u0)),
            ];
            Word {
                text: g.iter().map(|(c, _)| *c).collect(),
                quad,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn classes() -> Vec<String> {
        ["<blank>", "a", "b", "c", " "]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn ctc_drops_blanks_and_repeats() {
        let d = ctc_decode(
            &[1, 1, 0, 1, 2, 2, 4, 3, 0],
            &[0.9, 0.8, 0.1, 0.7, 0.6, 0.5, 0.9, 1.0, 0.2],
            &classes(),
        );
        assert_eq!(d.text(), "aab c");
        assert_eq!(d.steps, [0, 3, 4, 6, 7]);
        assert!((d.score() - (0.9 + 0.7 + 0.6 + 0.9 + 1.0) / 5.0).abs() < 1e-6);
    }

    #[test]
    fn words_map_time_steps_onto_the_line() {
        let d = ctc_decode(&[1, 2, 0, 4, 3, 0, 0, 0], &[1.0; 8], &classes());
        // 8 steps over a 320-wide input of which 160 is text, on a line 100 px wide.
        let q = [[0.0, 0.0], [100.0, 0.0], [100.0, 10.0], [0.0, 10.0]];
        let ws = words(&d, 8, 160, 320, &q, false);
        assert_eq!(ws.len(), 2);
        assert_eq!(ws[0].text, "ab");
        // "ab" runs from the line's start to the middle of the space's step:
        // (3 + 0.5) * 40 = 140 of 160 -> 87.5 px; "c" from there to the end
        // of the text, the line's right edge.
        assert_eq!(ws[0].quad[0], [0.0, 0.0]);
        assert_eq!(ws[0].quad[1], [87.5, 0.0]);
        assert_eq!(ws[1].text, "c");
        assert_eq!(ws[1].quad[0], [87.5, 0.0]);
        assert_eq!(ws[1].quad[1], [100.0, 0.0]);
        assert!(words(&d, 8, 160, 320, &q, true).is_empty());
    }

    /// A last word whose last character is seen early (a wide "m") still
    /// reaches the end of the text; two spaces in a row end a word at the
    /// later one; words never overlap.
    #[test]
    fn words_reach_the_spaces_and_the_end() {
        // a b _ _ c, with c seen at step 6 of 20 but the text 160 of 320 wide.
        let d = ctc_decode(&[1, 2, 4, 0, 4, 0, 3, 0, 0, 0], &[1.0; 10], &classes());
        let q = [[0.0, 0.0], [100.0, 0.0], [100.0, 10.0], [0.0, 10.0]];
        let ws = words(&d, 10, 160, 320, &q, false);
        assert_eq!(
            ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
            ["ab", "c"]
        );
        // The later space is step 4: (4 + 0.5) * 32 = 144 of 160 -> 90 px.
        assert_eq!(ws[0].quad[1], [90.0, 0.0]);
        assert_eq!(ws[1].quad[1], [100.0, 0.0]);
        assert!(ws[0].quad[1][0] <= ws[1].quad[0][0]);
    }

    #[test]
    fn crop_and_buckets() {
        let img = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        let c = crop_quad(
            &img,
            &[[10.0, 10.0], [110.0, 10.0], [110.0, 30.0], [10.0, 30.0]],
        );
        assert_eq!((c.img.width(), c.img.height(), c.rotated), (100, 20, false));
        assert_eq!(pick_bucket(&c.img, &[320, 800, 1600]), 320);
        let tall = crop_quad(&img, &[[0.0, 0.0], [10.0, 0.0], [10.0, 40.0], [0.0, 40.0]]);
        assert!(tall.rotated);
        assert_eq!((tall.img.width(), tall.img.height()), (40, 10));
        let mut buf = vec![1.0; 3 * REC_H * 320];
        let used = preprocess_into(&c.img, 320, &mut buf);
        assert_eq!(used, 240);
        // B of (10, 20, 30) is 30.
        assert!((buf[0] - (30.0 / 255.0 - 0.5) / 0.5).abs() < 1e-6);
        assert_eq!(buf[300], 0.0);
    }
}
