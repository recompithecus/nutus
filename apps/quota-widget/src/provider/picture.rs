//! A drawn picture as a buffer the compositor reads.

use std::ffi::CStr;
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};

use tiny_skia::Pixmap;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::{Format, WlShm};

use super::Provider;

const NAME: &CStr = c"denial-quota-widget";

/// A buffer of its own for each picture: there is one every two minutes at
/// most. It is destroyed once the compositor releases it.
pub fn buffer(pixels: &Pixmap, shm: &WlShm, queue: &QueueHandle<Provider>) -> io::Result<WlBuffer> {
    // SAFETY: NAME ends in a NUL, and the call gives a new descriptor.
    let fd = unsafe { libc::memfd_create(NAME.as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd is a fresh descriptor nothing else owns.
    let mut file = File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    let mut bytes = pixels.data().to_vec();
    // Premultiplied RGBA to the little-endian ARGB that every compositor takes.
    for pixel in bytes.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    file.write_all(&bytes)?;
    let size = |length: usize| i32::try_from(length).map_err(io::Error::other);
    let (width, height) = (pixels.width() as i32, pixels.height() as i32);
    let pool = shm.create_pool(file.as_fd(), size(bytes.len())?, queue, ());
    let buffer = pool.create_buffer(0, width, height, width * 4, Format::Argb8888, queue, ());
    pool.destroy();
    Ok(buffer)
}
