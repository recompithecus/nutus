//! The fonts a theme's package brings, `fonts/*.ttf` and `*.otf` in it, for
//! an app to give its text system while the theme is in use
//! (`denial_look_gpui::ui_font`). A font that cannot be used is skipped, said
//! once, and the next of the theme's families is drawn instead.

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The folder in a package.
pub(crate) const FOLDER: &str = "fonts";
const MOST: usize = 8;
const LARGEST: u64 = 8 * 1024 * 1024;

/// One font file. Two are equal when they are the same version of the same
/// file, whatever they hold.
#[derive(Clone, Debug)]
pub struct ThemeFont {
    version: Version,
    data: Arc<[u8]>,
}

/// A file as it was when it was read: a later one differs in one of these.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    path: PathBuf,
    device: u64,
    inode: u64,
    length: u64,
    changed: (i64, i64),
}

impl ThemeFont {
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The folder it is in, which its package's other fonts share.
    pub fn folder(&self) -> Option<&Path> {
        self.version.path.parent()
    }
}

impl PartialEq for ThemeFont {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version
    }
}

/// Whether `name` is one a font of a package has.
pub(crate) fn is_font(name: &Path) -> bool {
    name.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("ttf") || extension.eq_ignore_ascii_case("otf")
    })
}

/// The fonts in `package`, by their names. A file is read when it is not the
/// one read last time.
pub(crate) fn of(package: Option<&Path>) -> Vec<ThemeFont> {
    static READ: Mutex<Read> = Mutex::new(Read {
        fonts: Vec::new(),
        refused: BTreeSet::new(),
    });
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    read.take(versions(package))
}

struct Read {
    fonts: Vec<ThemeFont>,
    refused: BTreeSet<Version>,
}

impl Read {
    fn take(&mut self, versions: Vec<Version>) -> Vec<ThemeFont> {
        let mut fonts = Vec::new();
        for (ix, version) in versions.into_iter().enumerate() {
            let known = self.fonts.iter().find(|font| font.version == version);
            let font = match known {
                _ if self.refused.contains(&version) => continue,
                Some(font) if ix < MOST => Ok(font.clone()),
                _ if ix >= MOST => Err(format!("a theme has at most {MOST} fonts")),
                _ => read(&version).map(|data| ThemeFont {
                    version: version.clone(),
                    data,
                }),
            };
            match font {
                Ok(font) => fonts.push(font),
                Err(error) => {
                    log::warn!("{} is left out: {error}", version.path.display());
                    self.refused.insert(version);
                }
            }
        }
        self.fonts.clone_from(&fonts);
        fonts
    }
}

fn versions(package: Option<&Path>) -> Vec<Version> {
    let entries = package.and_then(|package| std::fs::read_dir(package.join(FOLDER)).ok());
    let paths = entries.into_iter().flatten().flatten();
    let mut versions: Vec<_> = paths
        .map(|entry| entry.path())
        .filter(|path| is_font(path))
        .filter_map(|path| {
            // Through a symlink, as profiles install theirs.
            let file = std::fs::metadata(&path)
                .ok()
                .filter(|file| file.is_file())?;
            Some(Version {
                path,
                device: file.dev(),
                inode: file.ino(),
                length: file.len(),
                changed: (file.ctime(), file.ctime_nsec()),
            })
        })
        .collect();
    versions.sort();
    versions
}

fn read(version: &Version) -> Result<Arc<[u8]>, String> {
    if version.length > LARGEST {
        return Err(format!("larger than {} MiB", LARGEST / 1024 / 1024));
    }
    let data = std::fs::read(&version.path).map_err(|error| error.to_string())?;
    match is_sfnt(&data) {
        true => Ok(data.into()),
        false => Err("not a TrueType or OpenType font".into()),
    }
}

/// A font's header: its kind, then a table of tables that are all in it.
fn is_sfnt(data: &[u8]) -> bool {
    let number = |at: usize| Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let Some(kind) = data.get(..4) else {
        return false;
    };
    let tables = data
        .get(4..6)
        .map_or(0, |n| u16::from_be_bytes([n[0], n[1]]));
    [&[0, 1, 0, 0], b"OTTO", b"true"].contains(&kind.try_into().unwrap_or(&[0; 4]))
        && tables > 0
        && (0..usize::from(tables)).all(|ix| {
            let (offset, length) = (number(20 + 16 * ix), number(24 + 16 * ix));
            offset.zip(length).is_some_and(|(offset, length)| {
                (offset as usize).saturating_add(length as usize) <= data.len()
            })
        })
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
