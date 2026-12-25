//! What the theme folders hold, told without opening a file: where each
//! theme's file is, which file it is, how large, and when it last changed.
//! While that is the same, so are the themes, and a page that follows them
//! has nothing to read.

use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::files::theme_dirs;
use crate::installed;

/// A file system's clock may tick only this often. A file that changed
/// within it can change again and look the same, so it is read once more.
const TICK: Duration = Duration::from_secs(2);

/// The theme files as they were at one time ([`crate::themes::list_after`]).
#[derive(Clone, Debug)]
pub struct Stamp {
    files: Vec<File>,
    /// Every change was long enough ago to have shown.
    settled: bool,
}

/// One theme's file, through any link to it.
#[derive(Clone, Debug, PartialEq)]
struct File {
    path: PathBuf,
    /// None when it cannot be looked at.
    is: Option<Identity>,
}

#[derive(Clone, Debug, PartialEq)]
struct Identity {
    device: u64,
    inode: u64,
    size: u64,
    /// Seconds and nanoseconds. The change time also moves when a file is
    /// written and its modification time put back.
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    /// The files now.
    pub(crate) fn now() -> Self {
        Self::at(SystemTime::now(), &theme_dirs())
    }

    fn at(now: SystemTime, dirs: &[PathBuf]) -> Self {
        let files: Vec<_> = installed::places(dirs)
            .map(|place| File {
                is: std::fs::metadata(&place.file).ok().map(|file| Identity {
                    device: file.dev(),
                    inode: file.ino(),
                    size: file.size(),
                    modified: (file.mtime(), file.mtime_nsec()),
                    changed: (file.ctime(), file.ctime_nsec()),
                }),
                path: place.file,
            })
            .collect();
        let before = now - TICK;
        let before = before
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let settled = files.iter().all(|file| {
            let changed = file.is.as_ref().map(|is| is.changed.0);
            changed.is_some_and(|changed| changed < before as i64)
        });
        Self { files, settled }
    }

    /// Whether what was read at this stamp is still so at `now`.
    pub(crate) fn holds(&self, now: &Self) -> bool {
        self.settled && self.files == now.files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A theme folder of its own, gone when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let name = format!("denial-look-stamp-{}-{test}", std::process::id());
            let root = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn stamp(&self, later: u64) -> Stamp {
            let now = SystemTime::now() + Duration::from_secs(later);
            Stamp::at(now, std::slice::from_ref(&self.0))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn it_holds_until_a_file_comes_goes_or_is_another() {
        let folder = Folder::new("another");
        let (dusk, dawn) = (folder.0.join("dusk.json"), folder.0.join("dawn.json"));
        fs::write(&dusk, "one").unwrap();
        let first = folder.stamp(10);
        assert!(first.holds(&folder.stamp(10)));
        // Replaced by one of the same size.
        fs::write(folder.0.join("new"), "two").unwrap();
        fs::rename(folder.0.join("new"), &dusk).unwrap();
        let second = folder.stamp(10);
        assert!(!first.holds(&second));
        fs::write(&dawn, "one").unwrap();
        let third = folder.stamp(10);
        assert!(!second.holds(&third));
        fs::remove_file(&dusk).unwrap();
        assert!(!third.holds(&folder.stamp(10)));
    }

    #[test]
    fn a_link_turned_elsewhere_is_another_file() {
        let folder = Folder::new("link");
        for name in ["one", "two"] {
            fs::write(folder.0.join(name), "same").unwrap();
        }
        let link = folder.0.join("dusk.json");
        std::os::unix::fs::symlink(folder.0.join("one"), &link).unwrap();
        let first = folder.stamp(10);
        fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(folder.0.join("two"), &link).unwrap();
        assert!(!first.holds(&folder.stamp(10)));
    }

    #[test]
    fn a_file_just_written_is_read_once_more() {
        let folder = Folder::new("fresh");
        fs::write(folder.0.join("dusk.json"), "one").unwrap();
        let fresh = folder.stamp(0);
        assert!(!fresh.holds(&folder.stamp(0)), "it may change unseen");
        let settled = folder.stamp(10);
        assert!(settled.holds(&folder.stamp(10)));
    }
}
