use image::{
    DynamicImage,
    imageops::{FilterType, crop_imm, resize},
};
use regex::Regex;
use std::{collections::HashMap, fs, path::Path};

pub fn pixels(image: &DynamicImage) -> Option<Vec<f32>> {
    let (w, h) = (image.width(), image.height());
    let short = w.min(h) as u64;
    if short == 0 {
        return None;
    }
    let (w, h) = (w as u64 * 224 / short, h as u64 * 224 / short);
    if w.max(h) > 32768 {
        return None;
    }
    let scaled = resize(&image.to_rgb8(), w as u32, h as u32, FilterType::CatmullRom);
    let offset = |n: u64| ((n - 224) as f32 / 2.).round_ties_even() as u32;
    let crop = crop_imm(&scaled, offset(w), offset(h), 224, 224).to_image();
    let mut x = Vec::with_capacity(224 * 224 * 3);
    for (k, (mean, sd)) in [
        (0.48145466, 0.26862954),
        (0.4578275, 0.2613026),
        (0.40821073, 0.2757771),
    ]
    .into_iter()
    .enumerate()
    {
        x.extend(crop.pixels().map(|p| (p[k] as f32 / 255. - mean) / sd));
    }
    Some(x)
}

pub struct Tokenizer {
    vocab: HashMap<String, u32>,
    merges: HashMap<(String, String), usize>,
    words: Regex,
    bytes: [char; 256],
}
impl Tokenizer {
    pub fn load(root: &Path) -> Option<Self> {
        let vocab = serde_json::from_slice(&fs::read(root.join("vocab.json")).ok()?).ok()?;
        let merges = fs::read_to_string(root.join("merges.txt"))
            .ok()?
            .lines()
            .skip(1)
            .enumerate()
            .filter_map(|(i, s)| s.split_once(' ').map(|(a, b)| ((a.into(), b.into()), i)))
            .collect();
        let mut extra = 255;
        let bytes = std::array::from_fn(|i| match i {
            33..=126 | 161..=172 | 174..=255 => i as u8 as char,
            _ => {
                extra += 1;
                char::from_u32(extra).unwrap()
            }
        });
        let words = Regex::new(r"'s|'t|'re|'ve|'m|'ll|'d|\p{L}+|\p{N}|[^\s\p{L}\p{N}]+").ok()?;
        Some(Self {
            vocab,
            merges,
            words,
            bytes,
        })
    }
    pub fn encode(&self, q: &str) -> Option<Vec<f32>> {
        let mut ids = vec![49406.];
        for word in self.words.find_iter(&q.to_lowercase()) {
            let mut w: Vec<_> = word
                .as_str()
                .bytes()
                .map(|b| self.bytes[b as usize].to_string())
                .collect();
            w.last_mut()?.push_str("</w>");
            while let Some((pair, _)) = w
                .windows(2)
                .filter_map(|p| self.merges.get_key_value(&(p[0].clone(), p[1].clone())))
                .min_by_key(|(_, i)| *i)
            {
                let mut next = Vec::new();
                let mut i = 0;
                while i < w.len() {
                    if w[i] == pair.0 && w.get(i + 1) == Some(&pair.1) {
                        next.push(format!("{}{}", pair.0, pair.1));
                        i += 2
                    } else {
                        next.push(w[i].clone());
                        i += 1
                    }
                }
                w = next;
            }
            for t in w {
                let id = *self.vocab.get(&t)?;
                if id >= 49406 {
                    return None;
                }
                ids.push(id as f32);
            }
        }
        if ids.len() == 1 {
            return None;
        }
        ids.truncate(76);
        ids.push(49407.);
        ids.resize(77, 0.);
        Some(ids)
    }
}
