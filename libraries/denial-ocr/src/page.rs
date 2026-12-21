//! What reading an image gives back: lines of text, each with its quad and
//! word quads in the image's own pixels.

use serde::{Deserialize, Serialize};

/// Four corners in image pixels: top-left, top-right, bottom-right,
/// bottom-left of the text as it reads.
pub type Quad = [[f32; 2]; 4];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub quad: Quad,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub text: String,
    /// Mean confidence of the line's characters, 0..1.
    pub score: f32,
    pub quad: Quad,
    /// Empty when the engine gives no word boxes, or for vertical text.
    #[serde(default)]
    pub words: Vec<Word>,
}

/// One read image.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Page {
    pub lines: Vec<Line>,
}

impl Page {
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The axis-aligned box around a quad: (x, y, w, h).
pub fn quad_bounds(q: &Quad) -> (f32, f32, f32, f32) {
    let xs = q.iter().map(|p| p[0]);
    let ys = q.iter().map(|p| p[1]);
    let x0 = xs.clone().fold(f32::INFINITY, f32::min);
    let x1 = xs.fold(f32::NEG_INFINITY, f32::max);
    let y0 = ys.clone().fold(f32::INFINITY, f32::min);
    let y1 = ys.fold(f32::NEG_INFINITY, f32::max);
    (x0, y0, x1 - x0, y1 - y0)
}
