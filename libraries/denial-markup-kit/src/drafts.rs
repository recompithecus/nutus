//! Drafts: Back keeps the marks, never the pixels, in
//! `~/.local/state/denial-markup/drafts/<sha1(path)>.json` for 7 days.
//! Opening the same file again brings them back.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::doc::Snapshot;

pub const EXPIRY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// `$XDG_STATE_HOME/denial-markup/drafts`, else under `~/.local/state`.
pub fn dir() -> Option<PathBuf> {
    dir_for("denial-markup")
}

/// `$XDG_STATE_HOME/<app>/drafts`, else under `~/.local/state`.
pub fn dir_for(app: &str) -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .map(|state| state.join(app).join("drafts"))
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Draft {
    path: String,
    /// Seconds since the epoch.
    kept: u64,
    width: u32,
    height: u32,
    #[serde(flatten)]
    snapshot: Snapshot,
}

fn file_for(dir: &Path, image: &Path) -> PathBuf {
    let absolute = std::path::absolute(image).unwrap_or_else(|_| image.to_path_buf());
    let hash = sha1_smol::Sha1::from(absolute.as_os_str().as_encoded_bytes()).digest().to_string();
    dir.join(format!("{hash}.json"))
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `snapshot` as the draft of `image`, `width` × `height` px.
pub fn keep(dir: &Path, image: &Path, (width, height): (u32, u32), snapshot: &Snapshot, now: SystemTime) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let draft = Draft {
        path: image.to_string_lossy().into_owned(),
        kept: seconds(now),
        width,
        height,
        snapshot: snapshot.clone(),
    };
    let file = file_for(dir, image);
    let partial = crate::save::partial(&file);
    std::fs::write(&partial, serde_json::to_vec(&draft).map_err(std::io::Error::other)?)?;
    std::fs::rename(&partial, &file)
}

/// The draft of `image`, if one was kept in the last 7 days for an image of
/// the same size. An expired or mismatched draft is removed.
pub fn take(dir: &Path, image: &Path, size: (u32, u32), now: SystemTime) -> Option<Snapshot> {
    let file = file_for(dir, image);
    let draft: Draft = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
    let fresh = seconds(now).saturating_sub(draft.kept) <= EXPIRY.as_secs();
    let same = (draft.width, draft.height) == size;
    if !fresh || !same {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    Some(draft.snapshot)
}

/// Forgets the draft of `image`: it was saved or discarded.
pub fn forget(dir: &Path, image: &Path) {
    let _ = std::fs::remove_file(file_for(dir, image));
}

/// Removes every draft older than 7 days.
pub fn prune(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let kept = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Draft>(&bytes).ok())
            .map(|draft| draft.kept);
        let expired = kept.is_none_or(|kept| seconds(now).saturating_sub(kept) > EXPIRY.as_secs());
        if expired && path.extension().is_some_and(|ext| ext == "json") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Mark, Shape};
    use crate::geom::Rect;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("markup-drafts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            marks: vec![Mark { id: 4, color: 2, shape: Shape::Arrow { a: [1.0, 2.0], b: [3.0, 4.0], width: 6.0 } }],
            crop: Some(Rect::new(0.0, 0.0, 10.0, 20.0)),
            extra: None,
        }
    }

    #[test]
    fn a_draft_comes_back_for_the_same_file_once() {
        let dir = scratch("round");
        let now = SystemTime::now();
        let image = Path::new("/p/shot.png");
        keep(&dir, image, (100, 200), &snapshot(), now).unwrap();
        assert_eq!(take(&dir, Path::new("/p/other.png"), (100, 200), now), None);
        assert_eq!(take(&dir, image, (100, 200), now), Some(snapshot()));
        forget(&dir, image);
        assert_eq!(take(&dir, image, (100, 200), now), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_draft_expires_after_7_days() {
        let dir = scratch("expiry");
        let then = SystemTime::now();
        let image = Path::new("/p/old.png");
        keep(&dir, image, (100, 200), &snapshot(), then).unwrap();
        let later = then + EXPIRY - Duration::from_secs(60);
        assert!(take(&dir, image, (100, 200), later).is_some());
        let too_late = then + EXPIRY + Duration::from_secs(60);
        assert_eq!(take(&dir, image, (100, 200), too_late), None);
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none(), "the expired draft is removed");
        keep(&dir, image, (100, 200), &snapshot(), then).unwrap();
        prune(&dir, too_late);
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_draft_for_a_changed_image_is_dropped() {
        let dir = scratch("size");
        let now = SystemTime::now();
        let image = Path::new("/p/changed.png");
        keep(&dir, image, (100, 200), &snapshot(), now).unwrap();
        assert_eq!(take(&dir, image, (100, 201), now), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_name_is_the_sha1_of_the_path() {
        let file = file_for(Path::new("/x"), Path::new("/p/shot.png"));
        // printf %s /p/shot.png | sha1sum
        assert_eq!(file, Path::new("/x/19bbcfad8a9befb118057bfdd3213b0242970344.json"));
    }
}
