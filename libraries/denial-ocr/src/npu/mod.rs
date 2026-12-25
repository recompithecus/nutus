//! The phone-NPU backend: PP-OCRv6 small as pre-built QNN context binaries
//! run by npud (phonewave `services/dsp/npud`, protocol v3).
//!
//! QNN stays inside npud; this side only speaks the socket and writes and
//! reads the tensors' dma-bufs. The connection and its four contexts are kept
//! between reads ("load once, run many"); any failure drops the connection,
//! which makes npud unload them, and the next read starts again.

mod convert;
pub mod wire;

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::error::EngineError;
use crate::pipeline::{Backend, BackendTiming, Shapes};
use wire::*;

/// Where npud is and what the models are called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpuConfig {
    pub socket: PathBuf,
    pub abstract_name: String,
    pub det: String,
    /// Recogniser context names, one per width bucket.
    pub recs: Vec<String>,
}

impl Default for NpuConfig {
    fn default() -> Self {
        Self {
            socket: "/run/npud/socket".into(),
            abstract_name: "denial-npud".into(),
            det: "ppocrv6s-det-1216x2688-a8w8".into(),
            recs: ["320", "800", "1600"]
                .iter()
                .map(|w| format!("ppocrv6s-rec-{w}-a16w8"))
                .collect(),
        }
    }
}

/// One loaded context and its mapped tensors.
pub struct Ctx {
    pub handle: u32,
    pub inputs: Vec<Mapped>,
    pub outputs: Vec<Mapped>,
}

impl Ctx {
    fn output(&mut self, name: &str) -> Result<&mut Mapped, EngineError> {
        self.outputs
            .iter_mut()
            .find(|t| t.info.name == name)
            .ok_or_else(|| EngineError::Failed(format!("context has no output {name}")))
    }
}

/// CTX_LOAD by model name.
pub fn load(s: &mut UnixStream, name: &str) -> Result<Ctx, EngineError> {
    let what = format!("load {name}");
    let path = name.as_bytes();
    let mut msg = Vec::with_capacity(REQ + 16 + path.len());
    msg.extend_from_slice(&req(OP_CTX_LOAD, 16 + path.len() as u32));
    msg.extend_from_slice(&0u32.to_le_bytes());
    msg.extend_from_slice(&(path.len() as u32).to_le_bytes());
    msg.extend_from_slice(&[0u8; 8]);
    msg.extend_from_slice(path);
    s.write_all(&msg).map_err(|e| io_error(e, &what))?;
    let mut fds = Vec::new();
    let mut head = [0u8; RSP];
    recv_exact_with_fds(s, &mut head, &mut fds).map_err(|e| io_error(e, &what))?;
    let rsp = parse_rsp(&head);
    if rsp.status != 0 {
        return Err(status_error(rsp.status, &what));
    }
    let mut info = [0u8; INFO];
    recv_exact_with_fds(s, &mut info, &mut fds).map_err(|e| io_error(e, &what))?;
    let (handle, n_in, n_out) = parse_info(&info);
    if n_in + n_out > MAX_FDS || n_in == 0 || n_out == 0 {
        return Err(EngineError::Failed(format!(
            "npud {what}: {n_in} inputs, {n_out} outputs"
        )));
    }
    let mut tb = vec![0u8; TENSOR * (n_in + n_out)];
    recv_exact_with_fds(s, &mut tb, &mut fds).map_err(|e| io_error(e, &what))?;
    if fds.len() != n_in + n_out {
        return Err(EngineError::Failed(format!(
            "npud {what}: {} descriptors for {} tensors",
            fds.len(),
            n_in + n_out
        )));
    }
    let mut mapped = Vec::with_capacity(fds.len());
    for (i, fd) in fds.into_iter().enumerate() {
        mapped.push(Mapped::new(
            parse_tensor(&tb[i * TENSOR..(i + 1) * TENSOR]),
            fd,
        )?);
    }
    let outputs = mapped.split_off(n_in);
    Ok(Ctx {
        handle,
        inputs: mapped,
        outputs,
    })
}

/// Fills the single input, runs the context.
/// Returns the time spent writing the input and npud's execute time.
pub fn run(
    s: &mut UnixStream,
    ctx: &mut Ctx,
    input: &[f32],
    what: &str,
) -> Result<BackendTiming, EngineError> {
    let [x] = ctx.inputs.as_mut_slice() else {
        return Err(EngineError::Failed(format!(
            "{what}: {} inputs, expected 1",
            ctx.inputs.len()
        )));
    };
    let at = Instant::now();
    x.write_f32(input)?;
    let write = at.elapsed();
    let rsp = call(s, OP_CTX_RUN, ctx.handle, what)?;
    if rsp.status != 0 {
        return Err(status_error(rsp.status, what));
    }
    Ok(BackendTiming {
        write,
        exec: Duration::from_nanos(rsp.time_ns),
        read: Duration::ZERO,
    })
}

struct Conn {
    stream: UnixStream,
    det: Ctx,
    /// (width, batch, context), narrowest first.
    recs: Vec<(usize, usize, Ctx)>,
    shapes: Shapes,
}

pub struct NpuBackend {
    permit: fn() -> bool,
    config: NpuConfig,
    conn: Option<Conn>,
    last: BackendTiming,
}

impl NpuBackend {
    pub fn new(config: NpuConfig) -> Self {
        Self {
            config,
            conn: None,
            permit: || true,
            last: BackendTiming::default(),
        }
    }

    /// A background caller can yield before each load and each graph run.
    pub fn while_allowed(mut self, permit: fn() -> bool) -> Self {
        self.permit = permit;
        self
    }

    fn check_priority(&self) -> Result<(), EngineError> {
        if (self.permit)() {
            Ok(())
        } else {
            Err(EngineError::Timeout("foreground request".into()))
        }
    }

    fn open(&self, deadline: Instant) -> Result<Conn, EngineError> {
        let mut s = connect(&self.config.socket, &self.config.abstract_name)?;
        set_deadline(&s, deadline)?;
        let ping = call(&mut s, OP_PING, 0, "ping")?;
        if ping.version < MIN_VERSION {
            // An older npud reads a CTX payload as the next request: never send one.
            return Err(EngineError::NoModel(format!(
                "npud protocol v{} has no context requests (needs v{MIN_VERSION})",
                ping.version
            )));
        }
        self.check_priority()?;
        let det = load(&mut s, &self.config.det)?;
        let dims = det
            .inputs
            .first()
            .map(|t| t.info.dims.clone())
            .unwrap_or_default();
        let [_, _, det_h, det_w] = dims[..] else {
            return Err(EngineError::Failed(format!(
                "detector input {dims:?} is not N x C x H x W"
            )));
        };
        let mut recs = Vec::new();
        for name in &self.config.recs {
            set_deadline(&s, deadline)?;
            self.check_priority()?;
            let ctx = load(&mut s, name)?;
            let d = ctx
                .inputs
                .first()
                .map(|t| t.info.dims.clone())
                .unwrap_or_default();
            let [batch, _, _, width] = d[..] else {
                return Err(EngineError::Failed(format!(
                    "{name} input {d:?} is not N x C x H x W"
                )));
            };
            recs.push((width, batch, ctx));
        }
        recs.sort_by_key(|r| r.0);
        let shapes = Shapes {
            det_h,
            det_w,
            buckets: recs.iter().map(|r| (r.0, r.1)).collect(),
        };
        Ok(Conn {
            stream: s,
            det,
            recs,
            shapes,
        })
    }

    /// Runs `f` on the connection; any error drops it (npud unloads).
    fn with<T>(
        &mut self,
        deadline: Instant,
        f: impl FnOnce(&mut Conn) -> Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        self.check_priority()?;
        let conn = self
            .conn
            .as_mut()
            .ok_or_else(|| EngineError::Failed("npud: not prepared".into()))?;
        let r = set_deadline(&conn.stream, deadline).and_then(|_| f(conn));
        if r.is_err() {
            self.conn = None;
        }
        r
    }
}

impl Backend for NpuBackend {
    fn name(&self) -> &str {
        "npud-ppocrv6s"
    }

    fn prepare(&mut self, deadline: Instant) -> Result<Shapes, EngineError> {
        if self.conn.is_none() {
            self.conn = Some(self.open(deadline)?);
        }
        Ok(self
            .conn
            .as_ref()
            .map(|c| c.shapes.clone())
            .unwrap_or_else(|| unreachable!()))
    }

    fn detect(&mut self, input: &[f32], deadline: Instant) -> Result<Vec<f32>, EngineError> {
        let (prob, timing) = self.with(deadline, |c| {
            let mut timing = run(&mut c.stream, &mut c.det, input, "detector")?;
            let out = c
                .det
                .outputs
                .first_mut()
                .ok_or_else(|| EngineError::Failed("detector has no output".into()))?;
            let at = Instant::now();
            let prob = out.read_f32()?;
            timing.read = at.elapsed();
            Ok((prob, timing))
        })?;
        self.last = timing;
        Ok(prob)
    }

    fn recognise(
        &mut self,
        width: usize,
        input: &[f32],
        deadline: Instant,
    ) -> Result<(Vec<i64>, Vec<f32>), EngineError> {
        let (out, timing) = self.with(deadline, |c| {
            let (_, _, ctx) =
                c.recs.iter_mut().find(|r| r.0 == width).ok_or_else(|| {
                    EngineError::Failed(format!("no recogniser for width {width}"))
                })?;
            let mut timing = run(&mut c.stream, ctx, input, "recogniser")?;
            let at = Instant::now();
            let idx = ctx.output("idx")?.read_i64()?;
            let conf = ctx.output("conf")?.read_f32()?;
            timing.read = at.elapsed();
            Ok(((idx, conf), timing))
        })?;
        self.last = timing;
        Ok(out)
    }

    fn last_timing(&self) -> BackendTiming {
        self.last
    }
}

#[cfg(test)]
mod tests;
