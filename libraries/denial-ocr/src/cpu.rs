//! The phone-CPU backend: the same PP-OCRv6 small models in fp32, run by
//! ONNX Runtime on the CPU.
//!
//! ONNX Runtime is loaded at run time (`ort`'s `load-dynamic`): nothing is
//! linked or downloaded at build time, and a phone without the library
//! fails this entry with `NoModel`, which the chain falls past.
//!
//! The model folder holds the fixed-shape files phase 1 built
//! (`build_sets.sh`): `det.onnx` (1 x 3 x 2688 x 1216), `rec_<W>.onnx` (one
//! per width bucket, argmax outputs `idx` and `conf`, the batch in the
//! input shape) and `rec.yml`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use ort::session::Session;
use ort::value::Tensor;

use crate::error::EngineError;
use crate::pipeline::{Backend, BackendTiming, Shapes};

/// Where to look for `libonnxruntime.so`, first hit wins.
pub fn default_library_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = std::env::var_os("ORT_DYLIB_PATH") {
        v.push(PathBuf::from(p));
    }
    v.push("/run/current-system/sw/lib/libonnxruntime.so".into());
    v.push("/usr/lib/libonnxruntime.so".into());
    v
}

pub struct CpuBackend {
    models: PathBuf,
    library: Vec<PathBuf>,
    threads: usize,
    loaded: Option<Loaded>,
    last: BackendTiming,
}

struct Loaded {
    det: Session,
    recs: Vec<(usize, usize, Session)>,
    shapes: Shapes,
}

impl CpuBackend {
    pub fn new(models: PathBuf, library: Vec<PathBuf>) -> Self {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        Self {
            models,
            library,
            threads,
            loaded: None,
            last: BackendTiming::default(),
        }
    }

    fn load(&self) -> Result<Loaded, EngineError> {
        init_runtime(&self.library)?;
        let det_path = self.models.join("det.onnx");
        if !det_path.exists() {
            return Err(EngineError::NoModel(format!(
                "{} is missing",
                det_path.display()
            )));
        }
        let det = self.session(&det_path)?;
        let dims = input_dims(&det)?;
        let [_, _, det_h, det_w] = dims[..] else {
            return Err(EngineError::Failed(format!(
                "det.onnx input is {dims:?}, not N x C x H x W"
            )));
        };
        let mut recs = Vec::new();
        for entry in std::fs::read_dir(&self.models)
            .map_err(|e| EngineError::NoModel(format!("{}: {e}", self.models.display())))?
        {
            let path = entry
                .map_err(|e| EngineError::NoModel(e.to_string()))?
                .path();
            let Some(width) = rec_width(&path) else {
                continue;
            };
            let s = self.session(&path)?;
            let batch = input_dims(&s)?.first().copied().unwrap_or(1);
            recs.push((width, batch, s));
        }
        if recs.is_empty() {
            return Err(EngineError::NoModel(format!(
                "no rec_<width>.onnx in {}",
                self.models.display()
            )));
        }
        recs.sort_by_key(|r| r.0);
        let shapes = Shapes {
            det_h,
            det_w,
            buckets: recs.iter().map(|r| (r.0, r.1)).collect(),
        };
        Ok(Loaded { det, recs, shapes })
    }

    fn session(&self, path: &Path) -> Result<Session, EngineError> {
        let fail = |e: ort::Error| EngineError::Failed(format!("{}: {e}", path.display()));
        Session::builder()
            .map_err(fail)?
            .with_intra_threads(self.threads)
            .map_err(fail)?
            .commit_from_file(path)
            .map_err(fail)
    }
}

/// `rec_800.onnx` -> 800.
fn rec_width(path: &Path) -> Option<usize> {
    path.file_name()?
        .to_str()?
        .strip_prefix("rec_")?
        .strip_suffix(".onnx")?
        .parse()
        .ok()
}

fn input_dims(s: &Session) -> Result<Vec<usize>, EngineError> {
    let input = s
        .inputs
        .first()
        .ok_or_else(|| EngineError::Failed("model has no input".into()))?;
    let shape = input
        .input_type
        .tensor_shape()
        .ok_or_else(|| EngineError::Failed("model input is not a tensor".into()))?;
    shape
        .iter()
        .map(|&d| {
            usize::try_from(d)
                .map_err(|_| EngineError::Failed(format!("model input {shape:?} is not fixed")))
        })
        .collect()
}

/// Loads ONNX Runtime once per process from the first path that exists.
fn init_runtime(paths: &[PathBuf]) -> Result<(), EngineError> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    let Some(lib) = paths.iter().find(|p| p.exists()) else {
        return Err(EngineError::NoModel(format!(
            "no libonnxruntime.so in {paths:?}"
        )));
    };
    let r = INIT.get_or_init(|| {
        ort::init_from(lib.display().to_string())
            .commit()
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    r.clone()
        .map_err(|e| EngineError::NoModel(format!("ONNX Runtime: {e}")))
}

impl Backend for CpuBackend {
    fn name(&self) -> &str {
        "onnxruntime-cpu"
    }

    fn prepare(&mut self, _deadline: Instant) -> Result<Shapes, EngineError> {
        if self.loaded.is_none() {
            self.loaded = Some(self.load()?);
        }
        Ok(self
            .loaded
            .as_ref()
            .map(|l| l.shapes.clone())
            .unwrap_or_else(|| unreachable!()))
    }

    fn detect(&mut self, input: &[f32], _deadline: Instant) -> Result<Vec<f32>, EngineError> {
        let l = self
            .loaded
            .as_mut()
            .ok_or_else(|| EngineError::Failed("not prepared".into()))?;
        let shape = [1usize, 3, l.shapes.det_h, l.shapes.det_w];
        let fail = |e: ort::Error| EngineError::Failed(format!("detector: {e}"));
        let at = Instant::now();
        let t = Tensor::from_array((shape, input.to_vec())).map_err(fail)?;
        let write = at.elapsed();
        let out = l.det.run(ort::inputs![t]).map_err(fail)?;
        let exec = at.elapsed() - write;
        let (_, data) = out[0].try_extract_tensor::<f32>().map_err(fail)?;
        let prob = data.to_vec();
        self.last = BackendTiming {
            write,
            exec,
            read: at.elapsed() - write - exec,
        };
        Ok(prob)
    }

    fn recognise(
        &mut self,
        width: usize,
        input: &[f32],
        _deadline: Instant,
    ) -> Result<(Vec<i64>, Vec<f32>), EngineError> {
        let l = self
            .loaded
            .as_mut()
            .ok_or_else(|| EngineError::Failed("not prepared".into()))?;
        let (_, batch, s) = l
            .recs
            .iter_mut()
            .find(|r| r.0 == width)
            .ok_or_else(|| EngineError::Failed(format!("no recogniser for width {width}")))?;
        let fail = |e: ort::Error| EngineError::Failed(format!("recogniser {width}: {e}"));
        let at = Instant::now();
        let t = Tensor::from_array((
            [*batch, 3, crate::pipeline::rec::REC_H, width],
            input.to_vec(),
        ))
        .map_err(fail)?;
        let write = at.elapsed();
        let out = s.run(ort::inputs![t]).map_err(fail)?;
        let exec = at.elapsed() - write;
        let (_, idx) = out["idx"].try_extract_tensor::<i64>().map_err(fail)?;
        let (_, conf) = out["conf"].try_extract_tensor::<f32>().map_err(fail)?;
        let result = (idx.to_vec(), conf.to_vec());
        self.last = BackendTiming {
            write,
            exec,
            read: at.elapsed() - write - exec,
        };
        Ok(result)
    }

    fn last_timing(&self) -> BackendTiming {
        self.last
    }
}
