use crate::clip::{Tokenizer, pixels};
use denial_ai_providers::{
    Access, Capability, Endpoint, Fit, Network, Reach, Registry, Request, Runtime, Service,
};
use denial_ocr::{
    Engine, EngineError,
    npu::{self, NpuBackend, NpuConfig, wire},
    pipeline::PipelineEngine,
    priority,
};
use std::{os::unix::net::UnixStream, path::Path, time::Instant};

pub const MODEL: &str = "clip-vit-base-patch32";
pub fn route(reg: &Registry) -> bool {
    reg.resolve(
        Capability::PhotoSearch,
        Request {
            service: Service::Photos,
            context: None,
            interactive: false,
        },
        Network::Offline,
        |r| {
            if r.model == MODEL
                && r.reach == Reach::Phone
                && matches!(r.endpoint, Endpoint::Local(Runtime::Npu))
            {
                Ok(())
            } else {
                Err(Fit::Unsupported)
            }
        },
        |_, _| Access::Missing,
    )
    .is_ok_and(|p| !p.routes().is_empty())
}
pub fn enabled() -> bool {
    match Registry::load() {
        Ok(Some(r)) if !r.order(Capability::PhotoSearch).is_empty() => route(&r),
        Err(_) => false,
        _ => {
            let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
                return false;
            };
            Registry::parse(&format!("version=1\n[capability.photo-search]\nceiling='phone'\nroutes=[{{provider='phone-npu',model='{MODEL}'}}]"),dir.into()).is_ok_and(|r|route(&r))
        }
    }
}
pub fn charging() -> bool {
    powered(&denial_privacy::conditions::Sysfs::default())
}
fn powered(sys: &denial_privacy::conditions::Sysfs) -> bool {
    sys.battery().is_some_and(|(_, powered)| powered)
}
fn permit_ocr(sys: &denial_privacy::conditions::Sysfs, cool: impl FnOnce(&Path) -> bool) -> bool {
    powered(sys) && cool(&sys.root)
}

pub fn ocr_allowed() -> bool {
    priority::available()
        && permit_ocr(
            &denial_privacy::conditions::Sysfs::default(),
            crate::thermal::cool,
        )
}
struct Graph {
    socket: UnixStream,
    ctx: npu::Ctx,
}
impl Graph {
    fn load(name: &str, end: Instant) -> Result<Self, EngineError> {
        let config = NpuConfig::default();
        let mut socket = wire::connect(&config.socket, &config.abstract_name)?;
        wire::set_deadline(&socket, end)?;
        let ping = wire::call(&mut socket, wire::OP_PING, 0, "ping")?;
        if ping.version < wire::MIN_VERSION || ping.status != 0 {
            return Err(EngineError::NoModel(String::new()));
        }
        let ctx = npu::load(&mut socket, name)?;
        let [out] = ctx.outputs.as_slice() else {
            return Err(EngineError::Failed(String::new()));
        };
        if out.info.dims != [1, 512] || out.info.dtype != wire::DT_F32 {
            return Err(EngineError::Failed(String::new()));
        }
        Ok(Self { socket, ctx })
    }
    fn execute(&mut self, values: &[f32], end: Instant) -> Result<Vec<f32>, EngineError> {
        wire::set_deadline(&self.socket, end)?;
        npu::run(&mut self.socket, &mut self.ctx, values, "embedding")?;
        let mut v = self.ctx.outputs[0].read_f32()?;
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !n.is_finite() || n == 0. || v.len() != 512 {
            return Err(EngineError::Failed(String::new()));
        }
        for x in &mut v {
            *x /= n
        }
        Ok(v)
    }
}
pub type Failure = &'static str;
fn encode(
    slot: &mut Option<Graph>,
    kind: &str,
    x: &[f32],
    background: bool,
) -> Result<Vec<f32>, Failure> {
    let end = Instant::now() + crate::timing::ENCODE_TIMEOUT;
    let call = || {
        if slot.is_none() {
            *slot = Some(Graph::load(&format!("{MODEL}-{kind}"), end)?)
        }
        if background && !priority::available() {
            return Err(EngineError::Timeout(String::new()));
        }
        slot.as_mut().unwrap().execute(x, end)
    };
    let mut call = call;
    call().map_err(|err| {
        *slot = None;
        if matches!(err, EngineError::Timeout(_) | EngineError::ServerError(_)) {
            "busy"
        } else {
            "unavailable"
        }
    })
}
#[derive(Default)]
pub struct Text {
    tokens: Option<Tokenizer>,
    graph: Option<Graph>,
}
impl Text {
    pub fn search(&mut self, q: &str) -> Result<Vec<f32>, Failure> {
        if !enabled() {
            return Err("unavailable");
        }
        if self.tokens.is_none() {
            self.tokens = Tokenizer::load(Path::new(
                "/run/current-system/sw/share/denial-photo-search",
            ))
        }
        let ids = self
            .tokens
            .as_ref()
            .ok_or("unavailable")?
            .encode(q)
            .ok_or("invalid")?;
        encode(&mut self.graph, "text", &ids, false)
    }
}
#[derive(Default)]
pub struct Background {
    vision: Option<Graph>,
    ocr: Option<PipelineEngine<NpuBackend>>,
}
impl Background {
    pub fn image(&mut self, image: &image::DynamicImage) -> Result<Vec<f32>, Failure> {
        let input = pixels(image).ok_or("invalid")?;
        if !priority::available() {
            return Err("busy");
        }
        encode(&mut self.vision, "vision", &input, true)
    }
    pub fn words(&mut self, image: &image::DynamicImage) -> Result<String, Failure> {
        if !ocr_allowed() {
            return Err("busy");
        }
        let engine = self.ocr.get_or_insert_with(|| {
            PipelineEngine::new(
                NpuBackend::new(NpuConfig::default()).while_allowed(ocr_allowed),
                "/run/current-system/sw/share/ocr/ppocrv6s/rec.yml".into(),
            )
        });
        engine
            .recognise(
                &image.to_rgba8(),
                Instant::now() + crate::timing::OCR_TIMEOUT,
            )
            .map(|p| p.text())
            .map_err(|_| "busy")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn photo_ocr_skips_thermal_reads_when_unplugged_and_resumes_on_usb() {
        let temp = tempfile::tempdir().unwrap();
        let sys = denial_privacy::conditions::Sysfs {
            root: temp.path().into(),
        };
        let put = |path: &str, value: &str| {
            let p = sys.root.join("class").join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, value).unwrap();
        };
        put("power_supply/bat/type", "Battery");
        put("power_supply/bat/capacity", "79");
        put("power_supply/bat/status", "Not charging");
        put("power_supply/usb/type", "USB");
        put("power_supply/usb/online", "1");
        assert!(permit_ocr(&sys, |_| true));
        put("power_supply/usb/online", "0");
        assert!(!permit_ocr(&sys, |_| panic!("unplugged")));
        put("power_supply/usb/online", "1");
        assert!(permit_ocr(&sys, |_| true));
        assert!(!permit_ocr(&sys, |_| false));
    }
}
