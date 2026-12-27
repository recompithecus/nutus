//! "Unlock declined": after Cancel, or three wrong passwords, nothing asks
//! for the keyring again until the next screen unlock or until Unlock is
//! tapped in Settings. The marker is the empty file `declined` in
//! `$XDG_RUNTIME_DIR/denial-ai/`, the same file Phonewave's
//! `denial-ai-providers` crate writes and reads (`Registry::reset_decline`),
//! so every service and the prompter agree. It lives in the runtime folder,
//! so a restart clears it.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// The marker in the runtime folder `runtime`.
pub fn path_in(runtime: &Path) -> PathBuf {
    runtime.join("denial-ai").join("declined")
}

/// The marker in `$XDG_RUNTIME_DIR`; none without an absolute one.
pub fn path() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    runtime.is_absolute().then(|| path_in(&runtime))
}

/// Whether prompts are held back. An unreadable folder counts as held
/// back: a prompt nobody wanted is the worse mistake.
pub fn is_set_at(marker: &Path) -> bool {
    marker.try_exists().unwrap_or(true)
}

pub fn set_at(marker: &Path) -> io::Result<()> {
    if let Some(folder) = marker.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    fs::write(marker, [])
}

pub fn clear_at(marker: &Path) -> io::Result<()> {
    match fs::remove_file(marker) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn is_set() -> bool {
    path().is_some_and(|marker| is_set_at(&marker))
}

pub fn set() -> io::Result<()> {
    set_at(&path().ok_or(io::ErrorKind::NotFound)?)
}

pub fn clear() -> io::Result<()> {
    path().map_or(Ok(()), |marker| clear_at(&marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_then_clear() {
        let folder = std::env::temp_dir().join(format!("denial-keyring-{}", std::process::id()));
        let marker = path_in(&folder);
        assert!(!is_set_at(&marker));
        set_at(&marker).unwrap();
        assert!(is_set_at(&marker));
        clear_at(&marker).unwrap();
        clear_at(&marker).unwrap();
        assert!(!is_set_at(&marker));
        fs::remove_dir_all(folder).unwrap();
    }
}
