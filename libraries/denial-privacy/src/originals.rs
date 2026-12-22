//! Kept originals: the unhidden file, for 24 h, so Undo can put it back
//! (the shell's card, or Markup later). One PNG and one JSON per hide in
//! `$XDG_STATE_HOME/denial-privacy/originals/`, named by the SHA-256 of
//! the hidden file, so the file as it is on disk finds its original. The
//! folder is 0700 and the files 0600: the unhidden picture is readable by
//! simon only, on a disk that is not encrypted.

use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::report::BoxPx;
use crate::settings::Detail;

/// How long an original is kept.
pub const KEEP_MS: u64 = 24 * 60 * 60 * 1000;

/// What is known beside a kept original.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub v: u32,
    /// The hidden file's path when it was hidden.
    pub path: String,
    pub boxes: Vec<BoxPx>,
    pub kinds: Vec<Detail>,
    /// How many finds were hidden.
    pub count: usize,
    pub at_ms: u64,
    pub expires_ms: u64,
    pub original_sha256: String,
}

/// The lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Writes `bytes` to `path` with mode 0600, through `<path>.partial` and a
/// rename.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = partial(path);
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// `<path>.partial`.
pub fn partial(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".partial");
    path.with_file_name(name)
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    /// `$XDG_STATE_HOME/denial-privacy/originals`, else under
    /// `~/.local/state`.
    pub fn user() -> Option<Self> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
        Some(Self { dir: state.join("denial-privacy").join("originals") })
    }

    fn png(&self, sha: &str) -> PathBuf {
        self.dir.join(format!("{sha}.png"))
    }

    fn json(&self, sha: &str) -> PathBuf {
        self.dir.join(format!("{sha}.json"))
    }

    /// Keeps `original` (the file's bytes before the hide) under the hash of
    /// the hidden file. Returns the kept PNG's path.
    pub fn keep(&self, hidden_sha: &str, original: &[u8], kept: &Kept) -> std::io::Result<PathBuf> {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.dir)?;
        let png = self.png(hidden_sha);
        write_private(&png, original)?;
        write_private(&self.json(hidden_sha), &serde_json::to_vec(kept).map_err(std::io::Error::other)?)?;
        Ok(png)
    }

    /// The kept original of the file whose hash is `sha`, while it is kept.
    pub fn find(&self, sha: &str, now_ms: u64) -> Option<(PathBuf, Kept)> {
        let kept: Kept = serde_json::from_slice(&std::fs::read(self.json(sha)).ok()?).ok()?;
        let png = self.png(sha);
        (kept.expires_ms > now_ms && png.exists()).then_some((png, kept))
    }

    /// Forgets the original kept under `sha`.
    pub fn remove(&self, sha: &str) {
        let _ = std::fs::remove_file(self.png(sha));
        let _ = std::fs::remove_file(self.json(sha));
    }

    /// Deletes every original past its time, whose file is gone, or with
    /// no readable record. Returns how many went.
    pub fn prune(&self, now_ms: u64, exists: impl Fn(&Path) -> bool) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        let mut gone = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(sha) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
                continue;
            };
            if path.extension().is_some_and(|e| e == "partial") {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "png") {
                continue;
            }
            let kept: Option<Kept> = std::fs::read(self.json(&sha)).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let stale = kept.is_none_or(|k| k.expires_ms <= now_ms || !exists(Path::new(&k.path)));
            if stale {
                self.remove(&sha);
                gone += 1;
            }
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("denial-privacy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store { dir: dir.join("originals") }
    }

    fn kept(path: &str, at: u64) -> Kept {
        Kept { v: 1, path: path.into(), boxes: vec![BoxPx { x: 1.0, y: 2.0, w: 3.0, h: 4.0 }], kinds: vec![Detail::Email], count: 1, at_ms: at, expires_ms: at + KEEP_MS, original_sha256: sha256_hex(b"orig") }
    }

    #[test]
    fn kept_files_are_private_and_found_by_the_hidden_hash() {
        let s = store("keep");
        let sha = sha256_hex(b"hidden");
        let png = s.keep(&sha, b"orig", &kept("/x.png", 1000)).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&s.dir), 0o700);
        assert_eq!(mode(&png), 0o600);
        assert_eq!(mode(&s.dir.join(format!("{sha}.json"))), 0o600);
        let (found, k) = s.find(&sha, 2000).unwrap();
        assert_eq!(found, png);
        assert_eq!(k.count, 1);
        assert!(s.find(&sha, 1000 + KEEP_MS).is_none(), "gone after 24 h");
        assert!(s.find(&sha256_hex(b"other"), 2000).is_none());
        s.remove(&sha);
        assert!(s.find(&sha, 2000).is_none());
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn prune_drops_old_ones_and_those_whose_file_is_gone() {
        let s = store("prune");
        let (a, b, c) = (sha256_hex(b"a"), sha256_hex(b"b"), sha256_hex(b"c"));
        s.keep(&a, b"1", &kept("/kept.png", 0)).unwrap();
        s.keep(&b, b"2", &kept("/kept.png", KEEP_MS)).unwrap();
        s.keep(&c, b"3", &kept("/deleted.png", KEEP_MS)).unwrap();
        std::fs::write(s.dir.join("junk.png"), b"x").unwrap();
        let gone = s.prune(KEEP_MS + 5, |p| p == Path::new("/kept.png"));
        assert_eq!(gone, 3, "the old one, the deleted file's, the one without a record");
        assert!(s.find(&b, KEEP_MS + 5).is_some());
        assert!(s.find(&a, 0).is_none());
        assert_eq!(store("none").prune(0, |_| true), 0);
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn sha256_is_hex() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
