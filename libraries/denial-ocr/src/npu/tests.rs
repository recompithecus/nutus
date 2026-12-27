//! The NPU client against a fake npud: the same bytes and descriptor
//! passing as the contract, memfds standing in for dma-bufs.

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;

const DET: (usize, usize) = (8, 16);
const REC_W: usize = 32;
const REC_B: usize = 2;
const STEPS: usize = 4;

#[derive(Default)]
struct Script {
    version: u32,
    busy_runs: bool,
    ops: Vec<u32>,
}

struct T {
    name: &'static str,
    dtype: u32,
    dims: Vec<usize>,
    fd: OwnedFd,
    bytes: usize,
}

fn memfd(bytes: usize) -> OwnedFd {
    let fd = unsafe { libc::memfd_create(c"fake-dmabuf".as_ptr(), libc::MFD_CLOEXEC) };
    assert!(fd >= 0);
    assert_eq!(unsafe { libc::ftruncate(fd, bytes as i64) }, 0);
    unsafe { OwnedFd::from_raw_fd(fd) }
}

fn tensor(name: &'static str, dtype: u32, dims: Vec<usize>) -> T {
    let el = if dtype == DT_F32 || dtype == DT_I32 {
        4
    } else {
        8
    };
    let bytes = dims.iter().product::<usize>() * el;
    T {
        name,
        dtype,
        dims,
        fd: memfd(bytes),
        bytes,
    }
}

fn describe(t: &T) -> Vec<u8> {
    let mut b = vec![0u8; TENSOR];
    b[..t.name.len()].copy_from_slice(t.name.as_bytes());
    b[64..68].copy_from_slice(&t.dtype.to_le_bytes());
    b[68..72].copy_from_slice(&(t.dims.len() as u32).to_le_bytes());
    for (i, d) in t.dims.iter().enumerate() {
        b[72 + 4 * i..76 + 4 * i].copy_from_slice(&(*d as u32).to_le_bytes());
    }
    b[120..128].copy_from_slice(&(t.bytes as u64).to_le_bytes());
    b[128..136].copy_from_slice(&(t.bytes as u64).to_le_bytes());
    b
}

fn send_with_fds(s: &UnixStream, bytes: &[u8], fds: &[i32]) {
    let mut iov = libc::iovec {
        iov_base: bytes.as_ptr() as *mut _,
        iov_len: bytes.len(),
    };
    let space = unsafe { libc::CMSG_SPACE((fds.len() * 4) as u32) } as usize;
    let mut cbuf = vec![0u8; space];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = cbuf.as_mut_ptr().cast();
    msg.msg_controllen = space as _;
    unsafe {
        let c = libc::CMSG_FIRSTHDR(&msg);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN((fds.len() * 4) as u32) as _;
        std::ptr::copy_nonoverlapping(fds.as_ptr(), libc::CMSG_DATA(c) as *mut i32, fds.len());
        assert_eq!(libc::sendmsg(s.as_raw_fd(), &msg, 0), bytes.len() as isize);
    }
}

fn rsp(status: i32, version: u32) -> [u8; RSP] {
    let mut b = [0u8; RSP];
    b[0..4].copy_from_slice(&status.to_le_bytes());
    b[4..8].copy_from_slice(&version.to_le_bytes());
    b
}

fn pread(fd: &OwnedFd, n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    assert_eq!(
        unsafe { libc::pread(fd.as_raw_fd(), b.as_mut_ptr().cast(), n, 0) },
        n as isize
    );
    b
}
fn pwrite(fd: &OwnedFd, b: &[u8]) {
    assert_eq!(
        unsafe { libc::pwrite(fd.as_raw_fd(), b.as_ptr().cast(), b.len(), 0) },
        b.len() as isize
    );
}

/// Serves one connection by the script.
fn serve(mut s: UnixStream, script: Arc<Mutex<Script>>) {
    let mut ctxs: Vec<(String, Vec<T>)> = Vec::new();
    loop {
        let mut h = [0u8; REQ];
        if s.read_exact(&mut h).is_err() {
            return;
        }
        let op = u32::from_le_bytes(h[0..4].try_into().unwrap());
        let flags = u32::from_le_bytes(h[4..8].try_into().unwrap());
        let version = {
            let mut sc = script.lock().unwrap();
            sc.ops.push(op);
            sc.version
        };
        match op {
            OP_PING => s.write_all(&rsp(0, version)).unwrap(),
            OP_CTX_LOAD => {
                let mut p = vec![0u8; flags as usize];
                s.read_exact(&mut p).unwrap();
                let name = String::from_utf8(p[16..].to_vec()).unwrap();
                let ts = if name.contains("det") {
                    vec![
                        tensor("x", DT_F32, vec![1, 3, DET.0, DET.1]),
                        tensor("fetch_name_0", DT_F32, vec![1, 1, DET.0, DET.1]),
                    ]
                } else if name.contains("rec") {
                    vec![
                        tensor("x", DT_F32, vec![REC_B, 3, 48, REC_W]),
                        tensor("conf", DT_F32, vec![REC_B, STEPS]),
                        tensor("idx", DT_I32, vec![REC_B, STEPS]),
                    ]
                } else {
                    s.write_all(&rsp(-libc::ENOENT, version)).unwrap();
                    continue;
                };
                let mut out = rsp(0, version).to_vec();
                let mut info = vec![0u8; INFO];
                info[0..4].copy_from_slice(&(ctxs.len() as u32 + 1).to_le_bytes());
                info[4..8].copy_from_slice(&1u32.to_le_bytes());
                info[8..12].copy_from_slice(&(ts.len() as u32 - 1).to_le_bytes());
                out.extend(info);
                for t in &ts {
                    out.extend(describe(t));
                }
                let fds: Vec<i32> = ts.iter().map(|t| t.fd.as_raw_fd()).collect();
                send_with_fds(&s, &out, &fds);
                ctxs.push((name, ts));
            }
            OP_CTX_RUN => {
                if script.lock().unwrap().busy_runs {
                    s.write_all(&rsp(-libc::EBUSY, version)).unwrap();
                    continue;
                }
                let (name, ts) = &ctxs[flags as usize - 1];
                if name.contains("det") {
                    // Probability = 0.9 where the red plane is bright.
                    let plane = DET.0 * DET.1;
                    let x = pread(&ts[0].fd, ts[0].bytes);
                    let vals: Vec<f32> = x
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| f32::from_le_bytes(*c))
                        .collect();
                    let prob: Vec<u8> = vals[2 * plane..]
                        .iter()
                        .flat_map(|&v| if v > 1.0 { 0.9f32 } else { 0.0 }.to_le_bytes())
                        .collect();
                    pwrite(&ts[1].fd, &prob);
                } else {
                    let idx: Vec<u8> = [1i32, 2, 0, 0, 3, 0, 0, 0]
                        .iter()
                        .flat_map(|v| v.to_le_bytes())
                        .collect();
                    pwrite(&ts[2].fd, &idx);
                    pwrite(
                        &ts[1].fd,
                        &[0.5f32; 8]
                            .iter()
                            .flat_map(|v| v.to_le_bytes())
                            .collect::<Vec<u8>>(),
                    );
                }
                s.write_all(&rsp(0, version)).unwrap();
            }
            _ => s.write_all(&rsp(-libc::ENOSYS, version)).unwrap(),
        }
    }
}

fn fake(version: u32) -> (NpuConfig, Arc<Mutex<Script>>, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "denial-ocr-npud-{}-{version}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("socket");
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).unwrap();
    let script = Arc::new(Mutex::new(Script {
        version,
        ..Default::default()
    }));
    let sc = script.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let sc = sc.clone();
            std::thread::spawn(move || serve(s, sc));
        }
    });
    let config = NpuConfig {
        socket: sock,
        abstract_name: format!("denial-ocr-test-none-{}", std::process::id()),
        det: "fake-det".into(),
        recs: vec!["fake-rec".into()],
    };
    (config, script, dir)
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn loads_contexts_runs_and_reads_typed_outputs() {
    let (config, script, dir) = fake(3);
    let mut b = NpuBackend::new(config);
    let shapes = b.prepare(soon()).unwrap();
    assert_eq!(
        shapes,
        Shapes {
            det_h: DET.0,
            det_w: DET.1,
            buckets: vec![(REC_W, REC_B)]
        }
    );
    let plane = DET.0 * DET.1;
    let mut input = vec![-1.0f32; 3 * plane];
    input[2 * plane + 5] = 2.0;
    let prob = b.detect(&input, soon()).unwrap();
    assert_eq!(prob.len(), plane);
    assert_eq!(prob[5], 0.9);
    assert_eq!(prob[6], 0.0);
    let (idx, conf) = b
        .recognise(REC_W, &vec![0.0; REC_B * 3 * 48 * REC_W], soon())
        .unwrap();
    assert_eq!(idx, [1, 2, 0, 0, 3, 0, 0, 0]);
    assert_eq!(conf, [0.5; 8]);
    // Load once, run many: a second detect sends no new loads.
    b.detect(&input, soon()).unwrap();
    let ops = script.lock().unwrap().ops.clone();
    assert_eq!(
        ops,
        [
            OP_PING,
            OP_CTX_LOAD,
            OP_CTX_LOAD,
            OP_CTX_RUN,
            OP_CTX_RUN,
            OP_CTX_RUN
        ]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_old_npud_is_no_model_and_gets_no_context_request() {
    let (config, script, dir) = fake(2);
    let mut b = NpuBackend::new(config);
    assert!(matches!(b.prepare(soon()), Err(EngineError::NoModel(_))));
    assert_eq!(script.lock().unwrap().ops, [OP_PING]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn busy_is_a_timeout_and_drops_the_connection() {
    let (config, script, dir) = fake(3);
    let mut b = NpuBackend::new(config);
    b.prepare(soon()).unwrap();
    script.lock().unwrap().busy_runs = true;
    let plane = DET.0 * DET.1;
    assert!(matches!(
        b.detect(&vec![0.0; 3 * plane], soon()),
        Err(EngineError::Timeout(_))
    ));
    assert!(b.conn.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_daemon_is_unreachable() {
    let config = NpuConfig {
        socket: "/nonexistent/npud.sock".into(),
        abstract_name: format!("denial-ocr-absent-{}", std::process::id()),
        ..NpuConfig::default()
    };
    assert!(matches!(
        NpuBackend::new(config).prepare(soon()),
        Err(EngineError::Unreachable(_))
    ));
}

#[test]
fn unknown_model_is_no_model() {
    let (mut config, _, dir) = fake(3);
    config.det = "missing".into();
    assert!(matches!(
        NpuBackend::new(config).prepare(soon()),
        Err(EngineError::NoModel(_))
    ));
    std::fs::remove_dir_all(dir).unwrap();
}
