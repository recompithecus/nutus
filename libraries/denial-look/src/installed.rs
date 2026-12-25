//! The themes installed as files ([`crate::theme_file`]), found by their id
//! in the data folders. A file is parsed when its content changed since it
//! was last read, and the same values give the same `&'static Theme`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::files::theme_dirs;
use crate::theme::{DENIAL, Theme};
use crate::theme_file::ThemeFile;

/// A larger file is refused.
const LARGEST: u64 = 1024 * 1024;

/// The installed theme `id`, read again if its file changed.
pub(crate) fn by_id(id: &str) -> Option<&'static Theme> {
    installed().find(&theme_dirs(), id)
}

/// Every installed theme, by id.
pub(crate) fn themes() -> Vec<&'static Theme> {
    let dirs = theme_dirs();
    let mut installed = installed();
    let ids = ids(&dirs);
    ids.iter()
        .filter_map(|id| installed.find(&dirs, id))
        .collect()
}

fn installed() -> MutexGuard<'static, Installed> {
    static INSTALLED: Mutex<Installed> = Mutex::new(Installed::new());
    INSTALLED.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Installed {
    /// What each id's file held when it was last read.
    files: BTreeMap<String, Version>,
    /// Every theme handed out. An app keeps `&'static` ones, as those
    /// compiled in are, so each distinct theme a file has held stays until
    /// the process ends: about 1 KB and its names. A theme's author, saving
    /// a thousand edits under one open app, costs that app 1 MB.
    themes: Vec<&'static Theme>,
}

struct Version {
    /// The content, or why it could not be read.
    read: Result<Vec<u8>, String>,
    /// What it gave; while it is refused, the last good theme of its id.
    theme: Option<&'static Theme>,
}

impl Installed {
    const fn new() -> Self {
        Self {
            files: BTreeMap::new(),
            themes: Vec::new(),
        }
    }

    /// The theme in the first of `dirs` that has a file for `id`; a bad one
    /// does not send the search on to the next folder. None when there is
    /// no file, when it has no section for apps, or when it is refused and
    /// none before it was good.
    fn find(&mut self, dirs: &[PathBuf], id: &str) -> Option<&'static Theme> {
        let file = is_id(id).then(|| first_file(dirs, id)).flatten();
        let Some(file) = file else {
            self.files.remove(id);
            return None;
        };
        let read = read(&file).map_err(|error| error.to_string());
        let before = self.files.get(id);
        if let Some(version) = before.filter(|version| version.read == read) {
            return version.theme;
        }
        let last_good = before.and_then(|version| version.theme);
        let parsed = read
            .as_deref()
            .map_err(String::clone)
            .and_then(|bytes| ThemeFile::parse(id, bytes));
        let theme = match parsed {
            Ok(Some(theme)) => {
                if !theme.unknown.is_empty() {
                    let unknown = theme.unknown.join(", ");
                    log::warn!("{}: ignored, not known: {unknown}", file.display());
                }
                Some(self.keep(theme))
            }
            Ok(None) => None,
            Err(error) => {
                log::warn!("{} is refused: {error}", file.display());
                last_good
            }
        };
        self.files.insert(id.to_owned(), Version { read, theme });
        theme
    }

    /// `file` as a theme for good: the one already kept with its values, if
    /// there is one.
    fn keep(&mut self, file: ThemeFile) -> &'static Theme {
        if let Some(theme) = self.themes.iter().find(|theme| file.is(theme)) {
            return theme;
        }
        let theme = file.leak();
        self.themes.push(theme);
        theme
    }
}

/// `[a-z0-9][a-z0-9-]*`, and not Denial's own.
fn is_id(id: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    id != DENIAL.id
        && id.bytes().next().is_some_and(plain)
        && id.bytes().all(|byte| plain(byte) || byte == b'-')
}

/// Through symlinks, as profiles install theirs.
fn first_file(dirs: &[PathBuf], id: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(format!("{id}.json")))
        .find(|path| path.is_file())
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LARGEST {
        return Err(io::Error::other("larger than 1 MiB"));
    }
    Ok(bytes)
}

fn ids(dirs: &[PathBuf]) -> BTreeSet<String> {
    dirs.iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter_map(|entry| {
            Some(
                entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_owned(),
            )
        })
        .filter(|id| is_id(id))
        .collect()
}

#[cfg(test)]
#[path = "installed_tests.rs"]
mod tests;
