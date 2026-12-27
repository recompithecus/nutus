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

    /// The names of its family, in every language it has them in: a text
    /// system finds a font by any of them. None in a font whose names cannot
    /// be read.
    pub fn families(&self) -> Vec<String> {
        families(&self.data).unwrap_or_default()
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

/// Whether `family` is a name the shell gives a font it loads from a package:
/// no theme names one, and no trusted font has one.
pub fn is_engine_name(family: &str) -> bool {
    let family = family.trim().to_ascii_lowercase();
    family.starts_with("theme-font-") || family.starts_with("theme-icons-")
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
        past: BTreeSet::new(),
    });
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    read.take(versions(package))
}

struct Read {
    fonts: Vec<ThemeFont>,
    /// Bad files, which stay bad until they are written again.
    refused: BTreeSet<Version>,
    /// Good for all that is known, but past the most a package has: each
    /// counts again when one before it goes. Said once.
    past: BTreeSet<Version>,
}

impl Read {
    fn take(&mut self, versions: Vec<Version>) -> Vec<ThemeFont> {
        let mut fonts = Vec::new();
        for (ix, version) in versions.into_iter().enumerate() {
            if ix >= MOST {
                if self.past.insert(version.clone()) {
                    let path = version.path.display();
                    log::warn!("{path} is left out: a theme has at most {MOST} fonts");
                }
                continue;
            }
            let known = self.fonts.iter().find(|font| font.version == version);
            let font = match known {
                _ if self.refused.contains(&version) => continue,
                Some(font) => Ok(font.clone()),
                None => read(&version).map(|data| ThemeFont {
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

/// What the `name` table of a font calls its family: names 1 and 16, and 21.
fn families(data: &[u8]) -> Option<Vec<String>> {
    let short = |data: &[u8], at: usize| {
        let bytes = data.get(at..at + 2)?;
        Some(usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
    };
    let long = |at: usize| Some(short(data, at)? << 16 | short(data, at + 2)?);
    let table = (0..short(data, 4)?)
        .map(|ix| 12 + 16 * ix)
        .find(|at| data.get(*at..at + 4) == Some(b"name"))?;
    let table = data.get(long(table + 8)?..)?.get(..long(table + 12)?)?;
    let texts = table.get(short(table, 4)?..)?;
    let mut families = Vec::new();
    for ix in 0..short(table, 2)? {
        let at = 6 + 12 * ix;
        if ![1, 16, 21].contains(&short(table, at + 6)?) {
            continue;
        }
        let (length, start) = (short(table, at + 8)?, short(table, at + 10)?);
        let text = texts.get(start..start + length)?;
        let family = match short(table, at)? {
            1 => text.iter().map(|&byte| char::from(byte)).collect(),
            _ => {
                let pairs = text.chunks_exact(2);
                let units: Vec<_> = pairs.map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
                String::from_utf16_lossy(&units)
            }
        };
        if !families.contains(&family) {
            families.push(family);
        }
    }
    Some(families)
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
