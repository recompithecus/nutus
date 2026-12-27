//! The themes installed as files or packages ([`crate::theme_file`]), found
//! by their id in the data folders. A file is parsed when its content
//! changed since it was last read, and the same values give the same
//! `&'static Theme`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::files::theme_dirs;
use crate::theme::{DENIAL, Surfaces, Theme};
use crate::theme_file::{Refused, ThemeFile};

/// The theme's file in a package's folder.
pub(crate) const PACKAGE_FILE: &str = "theme.json";
/// A larger file is refused.
const LARGEST: u64 = 1024 * 1024;

/// Where a theme is installed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub file: PathBuf,
    /// The folder of a package, `<id>/` with `theme.json` in it; none for a
    /// file on its own.
    pub package: Option<PathBuf>,
}

/// An installed theme, as its file last read well.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub place: Place,
    /// What it is called: its id when the file has no name.
    pub name: String,
    /// What it makes surfaces of, if it says.
    pub surfaces: Option<Surfaces>,
    /// The accent it suggests, 0xRRGGBB.
    pub accent: Option<u32>,
    /// None when the file has no section for apps, or never read well.
    pub theme: Option<&'static Theme>,
    /// Why the file is refused as it is now, in one plain line.
    pub problem: Option<String>,
}

/// The installed theme `id`, read again if its file changed.
pub(crate) fn by_id(id: &str) -> Option<Found> {
    installed().find(&theme_dirs(), id)
}

/// Every installed theme and its id.
pub(crate) fn all() -> Vec<(String, Found)> {
    let dirs = theme_dirs();
    let mut installed = installed();
    installed.every(&dirs)
}

/// Where every installed theme is, none of them opened.
pub(crate) fn places(dirs: &[PathBuf]) -> impl Iterator<Item = Place> {
    ids(dirs)
        .into_iter()
        .filter_map(move |id| first_place(dirs, &id))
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
    /// What it gave; while it is refused, what the last good one of its id
    /// did, if there was one.
    gave: Option<Gave>,
    refused: Option<Refused>,
}

/// What a file gives, as [`Found`] has it.
#[derive(Clone)]
struct Gave {
    name: String,
    surfaces: Option<Surfaces>,
    accent: Option<u32>,
    theme: Option<&'static Theme>,
}

impl Installed {
    const fn new() -> Self {
        Self {
            files: BTreeMap::new(),
            themes: Vec::new(),
        }
    }

    /// Every theme in `dirs` and its id, the ones that cannot be used too.
    fn every(&mut self, dirs: &[PathBuf]) -> Vec<(String, Found)> {
        let found = ids(dirs).into_iter().filter_map(|id| {
            let found = match is_id(&id) {
                true => self.find(dirs, &id)?,
                false => Found {
                    place: first_place(dirs, &id)?,
                    name: id.clone(),
                    surfaces: None,
                    accent: None,
                    theme: None,
                    problem: Some(format!(
                        "its id is longer than {LONGEST_ID} characters"
                    )),
                },
            };
            Some((id, found))
        });
        found.collect()
    }

    /// The theme in the first of `dirs` that has a file for `id`; a bad one
    /// does not send the search on to the next folder. None when there is
    /// no file.
    fn find(&mut self, dirs: &[PathBuf], id: &str) -> Option<Found> {
        let Some(place) = is_id(id).then(|| first_place(dirs, id)).flatten() else {
            self.files.remove(id);
            return None;
        };
        let read = read(&place.file).map_err(|error| error.to_string());
        let before = self.files.get(id);
        if before.is_none_or(|version| version.read != read) {
            let last_good = before.and_then(|version| version.gave.clone());
            let (gave, refused) = match self.gives(id, &place.file, &read) {
                Ok(gave) => (Some(gave), None),
                Err(refused) => {
                    log::warn!("{} is refused: {}", place.file.display(), refused.log);
                    (last_good, Some(refused))
                }
            };
            let version = Version {
                read,
                gave,
                refused,
            };
            self.files.insert(id.to_owned(), version);
        }
        let version = self.files.get(id)?;
        let refused = version.refused.as_ref();
        let named = refused.and_then(|refused| refused.name.clone());
        let gave = version.gave.clone().unwrap_or(Gave {
            name: named.unwrap_or(id.to_owned()),
            surfaces: None,
            accent: None,
            theme: None,
        });
        Some(Found {
            place,
            name: gave.name,
            surfaces: gave.surfaces,
            accent: gave.accent,
            theme: gave.theme,
            problem: refused.map(|refused| refused.reason.clone()),
        })
    }

    /// What `read` from `file` gives.
    fn gives(
        &mut self,
        id: &str,
        file: &Path,
        read: &Result<Vec<u8>, String>,
    ) -> Result<Gave, Refused> {
        let bytes = read.as_deref();
        let bytes = bytes.map_err(|error| Refused::new(error, "its file cannot be read"))?;
        let parsed = ThemeFile::parse(id, bytes)?;
        let theme = parsed.apps.map(|theme| {
            if !theme.unknown.is_empty() {
                let unknown = theme.unknown.join(", ");
                log::warn!("{}: ignored, not known: {unknown}", file.display());
            }
            self.keep(theme)
        });
        Ok(Gave {
            name: parsed.name.unwrap_or(id.to_owned()),
            surfaces: parsed.surfaces,
            accent: parsed.accent,
            theme,
        })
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

/// The most characters an id has, in the shell and Denial's settings too.
const LONGEST_ID: usize = 64;

/// `[a-z0-9][a-z0-9-]*`, at most [`LONGEST_ID`] of them, and not Denial's
/// own.
pub(crate) fn is_id(id: &str) -> bool {
    id.len() <= LONGEST_ID && is_written_as_id(id)
}

fn is_written_as_id(id: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    id != DENIAL.id
        && id.bytes().next().is_some_and(plain)
        && id.bytes().all(|byte| plain(byte) || byte == b'-')
}

/// The first folder that has the theme, as a package before a file on its
/// own. Through symlinks, as profiles install theirs.
fn first_place(dirs: &[PathBuf], id: &str) -> Option<Place> {
    dirs.iter().find_map(|dir| {
        let package = dir.join(id);
        let places = [
            Place {
                file: package.join(PACKAGE_FILE),
                package: Some(package),
            },
            Place {
                file: dir.join(format!("{id}.json")),
                package: None,
            },
        ];
        places.into_iter().find(|place| place.file.is_file())
    })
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
            let name = entry.file_name().into_string().ok()?;
            Some(name.strip_suffix(".json").unwrap_or(&name).to_owned())
        })
        .filter(|id| is_written_as_id(id))
        .collect()
}

#[cfg(test)]
#[path = "installed_tests.rs"]
mod tests;
