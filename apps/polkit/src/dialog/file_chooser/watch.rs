//! Says when the files the places come from change: `user-dirs.dirs` and
//! the GTK bookmarks, watched through their folders with inotify, so a
//! file written in place or replaced is seen alike.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// A message on the channel each time something in `folders` is written,
/// moved in, made or removed. Nothing when inotify is not there; folders
/// that do not exist are skipped. The watching thread lives as long as the
/// dialog.
pub fn folders(folders: &[&Path]) -> Option<async_channel::Receiver<()>> {
    // SAFETY: inotify_init1 takes flags and returns a descriptor or -1.
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_DELETE;
    let mut watched = 0;
    for folder in folders {
        let Ok(path) = CString::new(folder.as_os_str().as_bytes()) else {
            continue;
        };
        // SAFETY: `fd` is the descriptor made above; `path` is a valid C
        // string for the call.
        if unsafe { libc::inotify_add_watch(fd, path.as_ptr(), mask) } >= 0 {
            watched += 1;
        }
    }
    if watched == 0 {
        // SAFETY: `fd` is ours and closed once.
        unsafe { libc::close(fd) };
        return None;
    }
    let (sender, receiver) = async_channel::bounded(1);
    let spawned = std::thread::Builder::new()
        .name("places-watch".to_owned())
        .spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                // SAFETY: the buffer is valid for its length; `fd` stays
                // open for the thread's life.
                let read = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
                if read <= 0 {
                    break;
                }
                // One change is enough to read the places again; more
                // while that waits fold into it.
                if let Err(async_channel::TrySendError::Closed(())) = sender.try_send(()) {
                    break;
                }
            }
            // SAFETY: `fd` is ours and closed once.
            unsafe { libc::close(fd) };
        });
    spawned.ok().map(|_| receiver)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_in_a_watched_folder_is_said() {
        let folder = tempfile::tempdir().unwrap();
        let changes = folders(&[folder.path(), Path::new("/no/such/folder")]).unwrap();
        std::fs::write(folder.path().join("bookmarks"), b"file:///tmp\n").unwrap();
        let said = std::thread::spawn(move || changes.recv_blocking().is_ok());
        assert!(said.join().unwrap());
    }

    #[test]
    fn nothing_to_watch_is_nothing() {
        assert!(folders(&[Path::new("/no/such/folder")]).is_none());
    }
}
