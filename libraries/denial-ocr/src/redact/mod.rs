//! Auto-redact: which words of a read page to hide, and the boxes to hide.
//!
//! Each rule is a pattern over one OCR line; a match covers every word whose
//! characters it overlaps. The rules are deterministic and run on the phone
//! whatever reader served: emails, phone numbers, card numbers (Luhn),
//! IBANs (mod 97), IP addresses, API keys and tokens, one-time codes. Names
//! and street addresses are not found (they need a language model or the
//! contacts list). A port of the phase 1 `redact_rules.py`, with overlaps
//! between rules resolved (a phone number inside a card number is one hit).

mod rules;

use serde::Serialize;

use crate::page::{Line, Quad, quad_bounds};

pub use rules::Kind;

/// One thing to hide.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    pub kind: Kind,
    /// The matched text, trimmed; shown nowhere by default.
    pub text: String,
    /// Quads of the words it covers, in image pixels.
    pub words: Vec<Quad>,
}

/// An axis-aligned box in image pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Box padding above and below, as a share of the word's height: covers
/// ascenders, descenders and accents the line box may clip. There is none
/// sideways: a word box already reaches the middle of the spaces beside it
/// (`pipeline::rec::words`), and padding past that covered the edge of the
/// next word. (Phase 1 padded sideways too, to hide a last letter its word
/// boxes cut off; the word boxes no longer do.)
pub const PAD: f32 = 0.15;

/// Every hit on the page, line by line, in rule priority within a line.
pub fn find(lines: &[Line]) -> Vec<Hit> {
    let mut hits = Vec::new();
    for line in lines {
        let spans = word_spans(line);
        let mut taken: Vec<(usize, usize)> = Vec::new();
        for (kind, a, b) in rules::matches(&line.text) {
            if taken.iter().any(|&(x, y)| x < b && a < y) {
                continue;
            }
            let words: Vec<Quad> = line
                .words
                .iter()
                .zip(&spans)
                .filter_map(|(w, s)| s.filter(|&(x, y)| x < b && y > a).map(|_| w.quad))
                .collect();
            if words.is_empty() {
                continue;
            }
            taken.push((a, b));
            hits.push(Hit {
                kind,
                text: line.text[a..b].trim().to_string(),
                words,
            });
        }
    }
    hits
}

/// Byte span of each word inside the line's text, found left to right.
fn word_spans(line: &Line) -> Vec<Option<(usize, usize)>> {
    let mut pos = 0;
    line.words
        .iter()
        .map(|w| {
            let i = line.text.get(pos..)?.find(&w.text)? + pos;
            pos = i + w.text.len();
            Some((i, pos))
        })
        .collect()
}

/// The boxes for a hit: each word's bounds, padded by `PAD` of its height
/// above and below, clipped to the image.
pub fn boxes(hit: &Hit, img_w: u32, img_h: u32) -> Vec<Rect> {
    hit.words
        .iter()
        .map(|q| {
            let (x, y, w, h) = quad_bounds(q);
            let p = PAD * h;
            let x0 = x.max(0.0);
            let y0 = (y - p).max(0.0);
            let x1 = (x + w).min(img_w as f32);
            let y1 = (y + h + p).min(img_h as f32);
            Rect {
                x: x0,
                y: y0,
                w: (x1 - x0).max(0.0),
                h: (y1 - y0).max(0.0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
