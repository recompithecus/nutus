//! PP-OCR on fixed-shape models: everything but the two networks, shared by
//! every on-device entry. A `Backend` runs the detector and the recogniser
//! (npud on the NPU, ONNX Runtime on the CPU); `PipelineEngine` does the
//! rest the same way for both, so the NPU and the CPU entries differ only in
//! where the networks run. `run` holds the stages and their timing.

pub mod det;
pub mod dict;
pub mod geom;
pub mod rec;
pub mod resize;
mod run;
pub mod warp;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use image::RgbaImage;

use crate::engine::Engine;
use crate::error::EngineError;
use crate::page::Page;

/// The fixed shapes a backend's models take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shapes {
    pub det_h: usize,
    pub det_w: usize,
    /// (input width, batch) per recogniser, narrowest first.
    pub buckets: Vec<(usize, usize)>,
}

/// What a backend's last call spent: copying in, the network, copying out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BackendTiming {
    pub write: Duration,
    pub exec: Duration,
    pub read: Duration,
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
    /// The split of the last `detect` or `recognise`, when it measures one.
    fn last_timing(&self) -> BackendTiming {
        BackendTiming::default()
    }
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
    /// The same with other thresholds for finding lines than the default ones.
    pub fn with_params(self, params: det::DbParams) -> Self {
        Self { params, ..self }
    }

    fn classes(&mut self) -> Result<&[String], EngineError> {
        if self.classes.is_none() {
            self.classes = Some(dict::load(&self.dict).map_err(EngineError::NoModel)?);
        }
        Ok(self.classes.as_deref().unwrap_or_default())
    }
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
        let classes = self.classes.as_deref().unwrap_or_default();
        let page = run::read(&mut self.backend, classes, &self.params, img, deadline)?;
        if std::env::var_os("DENIAL_OCR_TIMING").is_some()
            && let Some(t) = &page.timing
        {
            eprintln!(
                "denial-ocr {}: {}",
                self.backend.name(),
                serde_json::to_string(t).unwrap_or_default()
            );
        }
        Ok(page)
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
        let t = page.timing.unwrap();
        assert_eq!((t.lines, t.batches), (1, 1));
        assert!(t.total >= t.det_pre + t.det_post);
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
