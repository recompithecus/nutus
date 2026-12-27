//! npud's context-binary requests (protocol v3): the bytes on the socket,
//! descriptor passing, and the mapped tensor buffers.
//!
//! Contract: `ocr-npud-contract.md` (source of truth: `npud-proto.h` on
//! recompithecus/phonewave `local/npud-context-binary`). Little-endian, no
//! padding; descriptors travel with SCM_RIGHTS on the first bytes of a
//! CTX_LOAD reply, one per tensor, inputs first.

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Instant;

use crate::error::EngineError;

pub const OP_PING: u32 = 1;
pub const OP_CTX_LOAD: u32 = 6;
pub const OP_CTX_RUN: u32 = 7;
pub const OP_CTX_UNLOAD: u32 = 8;
pub const MIN_VERSION: u32 = 3;
pub const REQ: usize = 16;
pub const RSP: usize = 48;
pub const INFO: usize = 80;
pub const TENSOR: usize = 136;
pub const MAX_FDS: usize = 16;

pub const DT_F32: u32 = 0x0232;
pub const DT_F16: u32 = 0x0216;
pub const DT_I32: u32 = 0x0032;
pub const DT_I64: u32 = 0x0064;
pub const DT_U32: u32 = 0x0132;
pub const DT_UFX8: u32 = 0x0408;
pub const DT_UFX16: u32 = 0x0416;
pub const DT_SFX8: u32 = 0x0308;

pub fn req(op: u32, flags: u32) -> [u8; REQ] {
    let mut b = [0u8; REQ];
    b[0..4].copy_from_slice(&op.to_le_bytes());
    b[4..8].copy_from_slice(&flags.to_le_bytes());
    b
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rsp {
    pub status: i32,
    pub version: u32,
    pub time_ns: u64,
}

pub fn parse_rsp(b: &[u8]) -> Rsp {
    Rsp {
        status: u32_at(b, 0) as i32,
        version: u32_at(b, 4),
        time_ns: u64_at(b, 40),
    }
}

/// What a non-zero status means for the chain (contract section 5).
pub fn status_error(status: i32, what: &str) -> EngineError {
    let m = |s: &str| format!("npud {what}: {s} ({status})");
    match -status {
        libc::EBUSY => EngineError::Timeout(m("busy: a game holds the NPU")),
        libc::ENOENT => EngineError::NoModel(m("no such model")),
        libc::EACCES => EngineError::NoModel(m("model outside the allowed folders")),
        libc::EINVAL => EngineError::Failed(m("bad request or not a usable context binary")),
        libc::EBADF => EngineError::Failed(m("unknown context handle")),
        libc::ENOSPC => EngineError::ServerError(m("too many contexts")),
        libc::ENOMEM => EngineError::ServerError(m("out of memory")),
        libc::EIO => EngineError::ServerError(m("QNN error")),
        _ => EngineError::ServerError(m("failed")),
    }
}

/// Maps an I/O error on the socket: a receive deadline is "busy".
pub fn io_error(e: std::io::Error, what: &str) -> EngineError {
    match e.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
            EngineError::Timeout(format!("npud {what}: no answer in time"))
        }
        _ => EngineError::Unreachable(format!("npud {what}: {e}")),
    }
}

/// Connects to the path socket, then the abstract one.
pub fn connect(path: &Path, abstract_name: &str) -> Result<UnixStream, EngineError> {
    match UnixStream::connect(path) {
        Ok(s) => Ok(s),
        Err(first) => {
            use std::os::linux::net::SocketAddrExt;
            let addr = std::os::unix::net::SocketAddr::from_abstract_name(abstract_name.as_bytes())
                .map_err(|e| EngineError::Unreachable(e.to_string()))?;
            UnixStream::connect_addr(&addr).map_err(|e| {
                EngineError::Unreachable(format!(
                    "npud: {}: {first}; @{abstract_name}: {e}",
                    path.display()
                ))
            })
        }
    }
}

/// Sets the socket's deadlines from the chain's; past it is a timeout.
pub fn set_deadline(s: &UnixStream, deadline: Instant) -> Result<(), EngineError> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(EngineError::Timeout("npud: out of time".into()));
    }
    s.set_read_timeout(Some(left))
        .and_then(|_| s.set_write_timeout(Some(left)))
        .map_err(|e| io_error(e, "deadline"))
}

/// One request header, one 48-byte reply.
pub fn call(s: &mut UnixStream, op: u32, flags: u32, what: &str) -> Result<Rsp, EngineError> {
    s.write_all(&req(op, flags))
        .map_err(|e| io_error(e, what))?;
    let mut b = [0u8; RSP];
    s.read_exact(&mut b).map_err(|e| io_error(e, what))?;
    Ok(parse_rsp(&b))
}

/// Reads up to `buf.len()` bytes with recvmsg, collecting passed fds.
fn recv_with_fds(s: &UnixStream, buf: &mut [u8], fds: &mut Vec<OwnedFd>) -> std::io::Result<usize> {
    let mut iov = libc::iovec {
        iov_base: buf.as_mut_ptr().cast(),
        iov_len: buf.len(),
    };
    let space = unsafe { libc::CMSG_SPACE((MAX_FDS * size_of::<libc::c_int>()) as u32) } as usize;
    let mut cbuf = vec![0u8; space];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = cbuf.as_mut_ptr().cast();
    msg.msg_controllen = space as _;
    let n = unsafe { libc::recvmsg(s.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut c = unsafe { libc::CMSG_FIRSTHDR(&msg) };
    while !c.is_null() {
        let h = unsafe { &*c };
        if h.cmsg_level == libc::SOL_SOCKET && h.cmsg_type == libc::SCM_RIGHTS {
            let data = unsafe { libc::CMSG_DATA(c) } as *const libc::c_int;
            let count = (h.cmsg_len as usize - unsafe { libc::CMSG_LEN(0) } as usize)
                / size_of::<libc::c_int>();
            for i in 0..count {
                let fd = unsafe { data.add(i).read_unaligned() };
                fds.push(unsafe { OwnedFd::from_raw_fd(fd) });
            }
        }
        c = unsafe { libc::CMSG_NXTHDR(&msg, c) };
    }
    Ok(n as usize)
}

/// Reads exactly `buf.len()` bytes; fds that come with any of them are kept.
pub fn recv_exact_with_fds(
    s: &UnixStream,
    buf: &mut [u8],
    fds: &mut Vec<OwnedFd>,
) -> std::io::Result<()> {
    let mut got = 0;
    while got < buf.len() {
        let n = recv_with_fds(s, &mut buf[got..], fds)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        got += n;
    }
    Ok(())
}

/// One tensor as CTX_LOAD describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct TensorInfo {
    pub name: String,
    pub dtype: u32,
    pub dims: Vec<usize>,
    /// 1 when `scale` and `offset` describe the quantisation.
    pub quant: u32,
    pub scale: f32,
    pub offset: i32,
    pub bytes: u64,
    pub alloc: u64,
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

pub fn parse_tensor(b: &[u8]) -> TensorInfo {
    let rank = (u32_at(b, 68) as usize).min(8);
    let dims = (0..rank).map(|i| u32_at(b, 72 + 4 * i) as usize).collect();
    TensorInfo {
        name: cstr(&b[0..64]),
        dtype: u32_at(b, 64),
        dims,
        quant: u32_at(b, 104),
        scale: f32::from_le_bytes(b[108..112].try_into().unwrap()),
        offset: u32_at(b, 112) as i32,
        bytes: u64_at(b, 120),
        alloc: u64_at(b, 128),
    }
}

/// (handle, n_inputs, n_outputs) from the 80-byte info block.
pub fn parse_info(b: &[u8]) -> (u32, usize, usize) {
    (u32_at(b, 0), u32_at(b, 4) as usize, u32_at(b, 8) as usize)
}

/// A tensor's dma-buf, mapped shared.
pub struct Mapped {
    pub info: TensorInfo,
    fd: OwnedFd,
    ptr: *mut u8,
    len: usize,
}

// The mapping is owned by this value and only touched through &mut self.
unsafe impl Send for Mapped {}

const DMA_BUF_IOCTL_SYNC: libc::c_ulong = 0x4008_6200;
const SYNC_READ: u64 = 1;
const SYNC_WRITE: u64 = 2;
const SYNC_END: u64 = 4;

impl Mapped {
    pub fn new(info: TensorInfo, fd: OwnedFd) -> Result<Self, EngineError> {
        let len = info.alloc as usize;
        if len < info.bytes as usize || len == 0 {
            return Err(EngineError::Failed(format!(
                "tensor {}: alloc {} < bytes {}",
                info.name, info.alloc, info.bytes
            )));
        }
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(EngineError::ServerError(format!(
                "mmap {}: {}",
                info.name,
                std::io::Error::last_os_error()
            )));
        }
        Ok(Self {
            info,
            fd,
            ptr: ptr.cast(),
            len,
        })
    }

    /// DMA_BUF_IOCTL_SYNC; a buffer that is not a dma-buf (a test's memfd)
    /// needs none, so ENOTTY is fine.
    fn sync(&self, flags: u64) -> Result<(), EngineError> {
        let r = unsafe { libc::ioctl(self.fd.as_raw_fd(), DMA_BUF_IOCTL_SYNC as _, &flags) };
        if r < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::ENOTTY) {
                return Err(EngineError::ServerError(format!(
                    "dma-buf sync {}: {e}",
                    self.info.name
                )));
            }
        }
        Ok(())
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.info.bytes as usize) }
    }

    /// Writes real values, converted to the tensor's type.
    pub fn write_f32(&mut self, v: &[f32]) -> Result<(), EngineError> {
        let n: usize = self.info.dims.iter().product();
        if v.len() != n {
            return Err(EngineError::Failed(format!(
                "tensor {}: {} values for {n}",
                self.info.name,
                v.len()
            )));
        }
        self.sync(SYNC_WRITE)?;
        let (dtype, scale, offset) = (self.info.dtype, self.info.scale, self.info.offset);
        let b = self.bytes_mut();
        let r = super::convert::encode(dtype, scale, offset, v, b);
        self.sync(SYNC_WRITE | SYNC_END)?;
        r
    }

    /// Reads the tensor as real values.
    pub fn read_f32(&mut self) -> Result<Vec<f32>, EngineError> {
        self.sync(SYNC_READ)?;
        let (dtype, scale, offset) = (self.info.dtype, self.info.scale, self.info.offset);
        let r = super::convert::decode_f32(dtype, scale, offset, self.bytes_mut());
        self.sync(SYNC_READ | SYNC_END)?;
        r
    }

    /// Reads the tensor as class indices.
    pub fn read_i64(&mut self) -> Result<Vec<i64>, EngineError> {
        self.sync(SYNC_READ)?;
        let (dtype, scale, offset) = (self.info.dtype, self.info.scale, self.info.offset);
        let r = super::convert::decode_i64(dtype, scale, offset, self.bytes_mut());
        self.sync(SYNC_READ | SYNC_END)?;
        r
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.ptr.cast(), self.len) };
    }
}
