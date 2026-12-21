//! PP-OCR on fixed-shape models: everything but the two networks, shared by
//! every on-device entry. A `Backend` runs the detector and the recogniser
//! (npud on the NPU, ONNX Runtime on the CPU); `PipelineEngine` does the
//! rest the same way for both, so the NPU and the CPU entries differ only in
//! where the networks run.

pub mod det;
pub mod dict;
pub mod geom;
pub mod rec;
pub mod resize;

use std::path::PathBuf;
use std::time::Instant;

use image::RgbaImage;

use crate::engine::Engine;
use crate::error::EngineError;
use crate::page::{Line, Page};

/// The fixed shapes a backend's models take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shapes {
    pub det_h: usize,
    pub det_w: usize,
    /// (input width, batch) per recogniser, narrowest first.
    pub buckets: Vec<(usize, usize)>,
}

/// Where the two networks run.
pub trait Backend: Send {
    fn name(&self) -> &str;
    /// Loads the models if they are not loaded, and says their shapes.
    fn prepare(&mut self, deadline: Instant) -> Result<Shapes, EngineError>;
    /// The detector on one `3 x det_h x det_w` input: the probability map.
    fn detect(&mut self, input: &[f32], deadline: Instant) -> Result<Vec<f32>, EngineError>;
    /// The recogniser of one bucket on `batch x 3 x 48 x width`: argmax
    /// class and its probability per time step, `batch x steps` each.
    fn recognise(
        &mut self,
        width: usize,
        input: &[f32],
        deadline: Instant,
    ) -> Result<(Vec<i64>, Vec<f32>), EngineError>;
}

/// An `Engine` from a backend, the dictionary file and DB thresholds.
pub struct PipelineEngine<B> {
    backend: B,
    dict: PathBuf,
    classes: Option<Vec<String>>,
    params: det::DbParams,
}

impl<B: Backend> PipelineEngine<B> {
    pub fn new(backend: B, dict: PathBuf) -> Self {
        Self {
            backend,
            dict,
            classes: None,
            params: det::DbParams::default(),
        }
    }

    fn classes(&mut self) -> Result<&[String], EngineError> {
        if self.classes.is_none() {
            self.classes = Some(dict::load(&self.dict).map_err(EngineError::NoModel)?);
        }
        Ok(self.classes.as_deref().unwrap_or_default())
    }
}

fn check(deadline: Instant, stage: &str) -> Result<(), EngineError> {
    if Instant::now() > deadline {
        return Err(EngineError::Timeout(format!("out of time before {stage}")));
    }
    Ok(())
}

impl<B: Backend> Engine for PipelineEngine<B> {
    fn name(&self) -> &str {
        self.backend.name()
    }

    fn boxes(&self) -> bool {
        true
    }

    fn recognise(&mut self, img: &RgbaImage, deadline: Instant) -> Result<Page, EngineError> {
        if img.width() == 0 || img.height() == 0 {
            return Ok(Page::default());
        }
        self.classes()?;
        let shapes = self.backend.prepare(deadline)?;
        check(deadline, "the detector")?;
        let (input, scale) = det::preprocess(img, shapes.det_h, shapes.det_w);
        let prob = self.backend.detect(&input, deadline)?;
        if prob.len() != shapes.det_h * shapes.det_w {
            return Err(EngineError::Failed(format!(
                "detector gave {} values",
                prob.len()
            )));
        }
        let boxes = det::postprocess(
            &prob,
            shapes.det_w,
            shapes.det_h,
            scale,
            img.width(),
            img.height(),
            &self.params,
        );
        check(deadline, "the recogniser")?;
        let widths: Vec<usize> = shapes.buckets.iter().map(|b| b.0).collect();
        let crops: Vec<(rec::Crop, usize)> = boxes
            .iter()
            .map(|(q, _)| {
                let c = rec::crop_quad(img, q);
                let b = rec::pick_bucket(&c.img, &widths);
                (c, b)
            })
            .collect();
        let classes = self.classes.as_deref().unwrap_or_default();
        let mut lines: Vec<Option<Line>> = vec![None; boxes.len()];
        for &(width, batch) in &shapes.buckets {
            let ids: Vec<usize> = (0..crops.len()).filter(|&i| crops[i].1 == width).collect();
            let per = 3 * rec::REC_H * width;
            for chunk in ids.chunks(batch.max(1)) {
                check(deadline, "a recogniser batch")?;
                let mut input = vec![0f32; batch * per];
                let used: Vec<usize> = chunk
                    .iter()
                    .enumerate()
                    .map(|(j, &i)| {
                        rec::preprocess_into(
                            &crops[i].0.img,
                            width,
                            &mut input[j * per..(j + 1) * per],
                        )
                    })
                    .collect();
                let (idx, conf) = self.backend.recognise(width, &input, deadline)?;
                if idx.len() != conf.len() || idx.len() % batch != 0 || idx.is_empty() {
                    return Err(EngineError::Failed(format!(
                        "recogniser gave {} / {} values",
                        idx.len(),
                        conf.len()
                    )));
                }
                let steps = idx.len() / batch;
                for (j, &i) in chunk.iter().enumerate() {
                    let r = j * steps..(j + 1) * steps;
                    let d = rec::ctc_decode(&idx[r.clone()], &conf[r], classes);
                    let quad = boxes[i].0;
                    let words = rec::words(&d, steps, used[j], width, &quad, crops[i].0.rotated);
                    let round1 = |v: f32| (v * 10.0).round() / 10.0;
                    let quad = quad.map(|p| p.map(round1));
                    lines[i] = Some(Line {
                        text: d.text(),
                        score: d.score(),
                        quad,
                        words,
                    });
                }
            }
        }
        Ok(Page {
            lines: lines
                .into_iter()
                .flatten()
                .filter(|l| !l.text.is_empty())
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A backend that sees one bright bar and reads "hi there" in it.
    struct Bar;

    impl Backend for Bar {
        fn name(&self) -> &str {
            "bar"
        }
        fn prepare(&mut self, _: Instant) -> Result<Shapes, EngineError> {
            Ok(Shapes {
                det_h: 40,
                det_w: 100,
                buckets: vec![(320, 2), (800, 1)],
            })
        }
        fn detect(&mut self, input: &[f32], _: Instant) -> Result<Vec<f32>, EngineError> {
            // Probability where the red plane (index 2) is bright.
            let plane = 40 * 100;
            Ok(input[2 * plane..3 * plane]
                .iter()
                .map(|&v| if v > 1.0 { 0.9 } else { 0.0 })
                .collect())
        }
        fn recognise(
            &mut self,
            width: usize,
            _input: &[f32],
            _: Instant,
        ) -> Result<(Vec<i64>, Vec<f32>), EngineError> {
            assert_eq!(width, 320);
            // classes: blank h i space t e r
            let one = [1i64, 2, 3, 4, 1, 5, 6, 5, 0, 0];
            let mut idx = one.to_vec();
            idx.extend([0i64; 10]);
            Ok((idx, vec![0.9; 20]))
        }
    }

    #[test]
    fn a_page_from_a_backend() {
        let dir = std::env::temp_dir().join(format!("denial-ocr-pipe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dict = dir.join("rec.yml");
        std::fs::write(
            &dict,
            "PostProcess:\n  character_dict:\n  - h\n  - i\n  - ' '\n  - t\n  - e\n  - r\n",
        )
        .unwrap();
        let mut img = RgbaImage::from_pixel(100, 40, image::Rgba([0, 0, 0, 255]));
        for y in 15..25 {
            for x in 20..80 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        let mut e = PipelineEngine::new(Bar, dict);
        let page = e
            .recognise(&img, Instant::now() + Duration::from_secs(5))
            .unwrap();
        assert_eq!(page.lines.len(), 1);
        assert_eq!(page.lines[0].text, "hi there");
        assert_eq!(
            page.lines[0]
                .words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>(),
            ["hi", "there"]
        );
        let past = e.recognise(&img, Instant::now() - Duration::from_millis(1));
        assert!(matches!(past, Err(EngineError::Timeout(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
