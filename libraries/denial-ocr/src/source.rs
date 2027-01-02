//! The config seam: where the ordered entry list comes from.
//!
//! Today one source: the built-in order, This phone (NPU) then This phone
//! (CPU). When the shared AI-providers file and crate exist, they become one
//! more `Source` variant here and nothing else changes: the chain, the
//! engines and the callers keep their shape (as speechd's `config::Source`).

use std::path::PathBuf;
use std::time::Duration;

use crate::chain::Entry;
use crate::engine::{Engine, Reach};
use crate::npu::{NpuBackend, NpuConfig};
use crate::pipeline::PipelineEngine;

pub const ROUTE_NPU: &str = "phone-npu/ppocrv6-small";
pub const ROUTE_CPU: &str = "phone-cpu/ppocrv6-small";
/// The NPU's time for one image: past it npud is busy, fall back.
pub const NPU_BUDGET: Duration = Duration::from_secs(2);
/// The CPU's: about 1-3.5 s measured per screenshot on asama; room for a
/// cold start.
pub const CPU_BUDGET: Duration = Duration::from_secs(20);

/// Paths the built-in entries use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    pub npu: NpuConfig,
    /// `rec.yml` for the NPU set (npud ships the binaries, nixos-nx809j this).
    pub npu_dict: PathBuf,
    /// The CPU set's folder: `det.onnx`, `rec_<W>.onnx`, `rec.yml`.
    pub cpu_models: PathBuf,
    /// Where to look for `libonnxruntime.so`.
    pub cpu_library: Vec<PathBuf>,
}

/// Where nixos-nx809j installs the OCR files (`ocrModels`, with
/// `cpuFallback` for the float models).
pub const SYSTEM_OCR: &str = "/run/current-system/sw/share/ocr/ppocrv6s";

/// Where the CPU set is looked for, in order: `DENIAL_OCR_CPU_MODELS`, the
/// user's folder under `data` (XDG_DATA_HOME), then the system folder.
fn cpu_candidates(env: Option<std::ffi::OsString>, data: &std::path::Path) -> Vec<PathBuf> {
    env.filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain([
            data.join("denial-ai/models/ppocrv6-small"),
            SYSTEM_OCR.into(),
        ])
        .collect()
}

/// The first folder that holds a CPU set (`det.onnx`), else the first.
fn cpu_folder(candidates: &[PathBuf]) -> PathBuf {
    candidates
        .iter()
        .find(|d| d.join("det.onnx").exists())
        .unwrap_or(&candidates[0])
        .clone()
}

impl Default for BuiltIn {
    fn default() -> Self {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("/nonexistent"));
        Self {
            npu: NpuConfig::default(),
            npu_dict: PathBuf::from(SYSTEM_OCR).join("rec.yml"),
            cpu_models: cpu_folder(&cpu_candidates(
                std::env::var_os("DENIAL_OCR_CPU_MODELS"),
                &data,
            )),
            #[cfg(feature = "cpu")]
            cpu_library: crate::cpu::default_library_paths(),
            #[cfg(not(feature = "cpu"))]
            cpu_library: Vec::new(),
        }
    }
}

/// Where the entry list comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn(BuiltIn),
}

impl Default for Source {
    fn default() -> Self {
        Self::BuiltIn(BuiltIn::default())
    }
}

impl Source {
    /// The ordered entries for OCR that `limit` allows. The chain checks the
    /// limit again; a source filters so nothing out of reach is even built.
    pub fn entries(&self, limit: Reach) -> Vec<Entry> {
        let all = match self {
            Self::BuiltIn(b) => built_in(b),
        };
        all.into_iter().filter(|e| e.reach <= limit).collect()
    }
}

fn entry(route: &str, display: &str, budget: Duration, engine: Box<dyn Engine>) -> Entry {
    Entry {
        route: route.into(),
        display: display.into(),
        reach: Reach::Phone,
        budget,
        engine,
    }
}

fn built_in(b: &BuiltIn) -> Vec<Entry> {
    let mut v = vec![entry(
        ROUTE_NPU,
        "This phone (NPU)",
        NPU_BUDGET,
        Box::new(PipelineEngine::new(
            NpuBackend::new(b.npu.clone()),
            b.npu_dict.clone(),
        )),
    )];
    #[cfg(feature = "cpu")]
    v.push(entry(
        ROUTE_CPU,
        "This phone (CPU)",
        CPU_BUDGET,
        Box::new(PipelineEngine::new(
            crate::cpu::CpuBackend::new(b.cpu_models.clone(), b.cpu_library.clone()),
            b.cpu_models.join("rec.yml"),
        )),
    ));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_then_the_user_then_the_system() {
        let dir = std::env::temp_dir().join(format!("denial-ocr-cand-{}", std::process::id()));
        let data = dir.join("data");
        let user = data.join("denial-ai/models/ppocrv6-small");
        let env = dir.join("env");
        let set = |d: &PathBuf| {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("det.onnx"), b"").unwrap();
        };
        let order = cpu_candidates(Some(env.clone().into()), &data);
        assert_eq!(
            order,
            [env.clone(), user.clone(), PathBuf::from(SYSTEM_OCR)]
        );
        // An empty variable is no variable.
        assert_eq!(
            cpu_candidates(Some("".into()), &data),
            [user.clone(), PathBuf::from(SYSTEM_OCR)]
        );
        assert_eq!(cpu_candidates(None, &data).len(), 2);
        // Nothing anywhere: the system folder is not on this host either,
        // so the variable's folder is named (the entry then says no-model).
        if !PathBuf::from(SYSTEM_OCR).join("det.onnx").exists() {
            assert_eq!(cpu_folder(&order), env);
            set(&user);
            assert_eq!(
                cpu_folder(&order),
                user,
                "the user's set when the variable's folder has none"
            );
            set(&env);
            assert_eq!(cpu_folder(&order), env, "the variable wins");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_user_set_wins_then_the_system_one() {
        let dir = std::env::temp_dir().join(format!("denial-ocr-cpu-{}", std::process::id()));
        let (user, system) = (dir.join("user"), dir.join("system"));
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("det.onnx"), b"").unwrap();
        assert_eq!(cpu_folder(&[user.clone(), system.clone()]), system);
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("det.onnx"), b"").unwrap();
        assert_eq!(cpu_folder(&[user.clone(), system]), user);
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(
            cpu_folder(&["/nonexistent/a".into()]),
            PathBuf::from("/nonexistent/a")
        );
    }

    #[test]
    fn built_in_order_is_npu_then_cpu_both_on_the_phone() {
        let e = Source::default().entries(Reach::Phone);
        let routes: Vec<&str> = e.iter().map(|e| e.route.as_str()).collect();
        #[cfg(feature = "cpu")]
        assert_eq!(routes, [ROUTE_NPU, ROUTE_CPU]);
        #[cfg(not(feature = "cpu"))]
        assert_eq!(routes, [ROUTE_NPU]);
        assert!(
            e.iter()
                .all(|e| e.reach == Reach::Phone && e.engine.boxes())
        );
        // A wider limit adds nothing today: there is no remote entry yet.
        assert_eq!(Source::default().entries(Reach::Cloud).len(), e.len());
    }
}
