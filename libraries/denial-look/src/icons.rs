//! The icons a theme brings, in `<data dir>/denial/themes/<id>/icons`:
//! `<meaning>.svg`, and `<meaning>.on.svg` for the same one while what it
//! stands for is on. A meaning the family lacks is drawn as Denial's own.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::icon_file::{Drawing, LARGEST};
use crate::installed::PACKAGE_FILE;

/// The folder in a package.
pub(crate) const FOLDER: &str = "icons";
/// The stroke where a theme gives none, Denial's own, in units of the 24
/// grid.
const DENIAL_STROKE: f64 = 2.;
/// What `icons.stroke` may be. Thinner is lost at 18 pixels, and wider
/// closes the small gaps.
const STROKES: std::ops::RangeInclusive<f64> = 0.5..=4.;
/// A family that covers less of what the apps draw, in percent, is left out
/// whole: half of one beside Denial's own is worse than none.
const LEAST_SHARE: usize = 80;
/// SVG files, whatever else is beside them.
const MOST_FILES: usize = 1000;
/// Entries of any kind, where the walk of the folder ends. A folder is
/// listed in no fixed order, so one with more is left out whole.
const MOST_ENTRIES: usize = 10_000;

/// Every meaning the apps draw, and whether it needs a second drawing for
/// on, from the list the shell shares.
static MEANINGS: LazyLock<Vec<(String, bool)>> = LazyLock::new(|| {
    let list: Value = serde_json::from_str(include_str!("../theme_icons/meanings.json"))
        .expect("the shared list of meanings");
    let meanings = list["meanings"].as_array().into_iter().flatten();
    meanings
        .filter(|meaning| {
            let readers = meaning["readers"].as_array();
            readers.is_some_and(|readers| readers.iter().any(|reader| reader == "apps"))
        })
        .filter_map(|meaning| Some((meaning["name"].as_str()?.to_owned(), meaning["on"] == true)))
        .collect()
});

/// Whether `name` is a meaning the apps draw, or one of those with `.on`.
pub fn is_drawn(name: &str) -> bool {
    let (meaning, on) = match name.strip_suffix(".on") {
        Some(meaning) => (meaning, true),
        None => (name, false),
    };
    let known = MEANINGS.iter().find(|(known, _)| known == meaning);
    known.is_some_and(|(_, paired)| *paired || !on)
}

/// One theme's drawings, as SVGs the apps' renderer takes. Two with the same
/// drawings are equal.
#[derive(Debug, PartialEq, Eq)]
pub struct IconFamily {
    /// Names this very set of drawings: the apps' renderer keeps what it
    /// drew by path, so another set needs other paths.
    pub key: u64,
    drawings: BTreeMap<String, String>,
}

impl IconFamily {
    /// The SVG for `name`, a meaning or one with `.on`.
    pub fn svg(&self, name: &str) -> Option<&str> {
        self.drawings.get(name).map(String::as_str)
    }

    /// The family of the theme package `folder`, from its `icons` folder and
    /// `icons.stroke` in its `theme.json`; None when it has none, or one that
    /// is left out, which is said. It reads files: not for the thread that
    /// draws.
    pub fn read(folder: &Path) -> Option<Self> {
        match Self::parse(folder) {
            Ok(family) => family,
            Err(why) => {
                log::warn!("theme icons in {} left out: {why}", folder.display());
                None
            }
        }
    }

    fn parse(folder: &Path) -> Result<Option<Self>, String> {
        let icons = folder.join(FOLDER);
        if !icons.is_dir() {
            return Ok(None);
        }
        let names: BTreeSet<_> = listed(&icons)?.into_iter().collect();
        let stroke = stroke(&folder.join(PACKAGE_FILE))?;

        let take = |name: &str| {
            let file = icons.join(format!("{name}.svg"));
            if !names.contains(&file) {
                return None;
            }
            match read(&file) {
                Ok(Some(drawing)) if !drawing.is_seen(stroke) => {
                    log::warn!(
                        "theme icon {} skipped: it draws nothing, or too faintly",
                        file.display()
                    );
                    None
                }
                Ok(drawing) => drawing.map(|drawing| drawing.svg(stroke)),
                Err(why) => {
                    log::warn!("theme icon {} skipped: {why}", file.display());
                    None
                }
            }
        };
        let mut drawings = BTreeMap::new();
        let mut covered = 0;
        for (meaning, paired) in MEANINGS.iter() {
            let off = take(meaning);
            let name = format!("{meaning}.on");
            let on = if *paired { take(&name) } else { None };
            // Half of a pair would hide whether the thing is on.
            let (Some(off), true) = (off, !paired || on.is_some()) else {
                continue;
            };
            drawings.insert(meaning.clone(), off);
            drawings.extend(on.map(|on| (name, on)));
            covered += 1;
        }
        let wanted = MEANINGS.len();
        if covered * 100 < wanted * LEAST_SHARE {
            return Err(format!(
                "{covered} of the {wanted} the apps draw, and it needs {LEAST_SHARE} %"
            ));
        }
        let mut hasher = DefaultHasher::new();
        drawings.hash(&mut hasher);
        Ok(Some(Self {
            key: hasher.finish(),
            drawings,
        }))
    }
}

/// The icons of `package`, read when a file of them is not as it was last
/// time. While the theme's own file is `refused` it keeps the ones it had, as
/// it keeps its values.
pub(crate) fn of(package: Option<&Path>, refused: bool) -> Option<Arc<IconFamily>> {
    static READ: Mutex<Option<Read>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(package) = package else {
        *read = None;
        return None;
    };
    let last = read.take().filter(|last| last.package == package);
    if refused {
        let family = last.as_ref().and_then(|last| last.family.clone());
        *read = last;
        return family;
    }
    let seen = versions(package);
    let family = match last {
        Some(last) if last.seen == seen => last.family,
        _ => IconFamily::read(package).map(Arc::new),
    };
    *read = Some(Read {
        package: package.to_owned(),
        seen,
        family: family.clone(),
    });
    family
}

/// What was read last, and the files as they were then.
struct Read {
    package: PathBuf,
    seen: Seen,
    family: Option<Arc<IconFamily>>,
}

/// A file as it was when it was read: a later one differs in one of these.
type Version = (u64, u64, u64, i64, i64);

/// What a family is read from, as it was, or why its folder is left out.
type Seen = Result<BTreeMap<PathBuf, Version>, String>;

/// The files a family is made of, through links.
fn versions(package: &Path) -> Seen {
    let icons = package.join(FOLDER);
    let files = if icons.is_dir() {
        listed(&icons)?
    } else {
        Vec::new()
    };
    let versions = files.into_iter().chain([package.join(PACKAGE_FILE)]);
    Ok(versions
        .filter_map(|path| {
            let file = std::fs::metadata(&path).ok()?;
            let changed = (file.ctime(), file.ctime_nsec());
            let version = (file.dev(), file.ino(), file.len(), changed.0, changed.1);
            Some((path, version))
        })
        .collect())
}

/// The icons in `folder`, by their names alone; what else is there is passed
/// over. Both a first read and the look for a change go by it.
fn listed(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut icons = Vec::new();
    let entries = std::fs::read_dir(folder).map_err(|error| error.to_string())?;
    for (count, entry) in entries.enumerate() {
        if count == MOST_ENTRIES {
            return Err(format!("more than {MOST_ENTRIES} entries in the folder"));
        }
        let path = entry.map_err(|error| error.to_string())?.path();
        if !is_icon(&path) {
            continue;
        }
        if icons.len() == MOST_FILES {
            return Err(format!("more than {MOST_FILES} icons"));
        }
        icons.push(path);
    }
    Ok(icons)
}

/// Whether `name` is one an icon of a package has.
pub(crate) fn is_icon(name: &Path) -> bool {
    name.extension().is_some_and(|extension| extension == "svg")
}

/// The drawing in `file`, through links, as profiles install theirs; None
/// for anything but a file, such as a pipe.
fn read(file: &Path) -> Result<Option<Drawing>, String> {
    let facts = std::fs::metadata(file).map_err(|error| error.to_string())?;
    if !facts.is_file() {
        return Ok(None);
    }
    if facts.len() > LARGEST as u64 {
        return Err("larger than 64 KiB".into());
    }
    let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
    Drawing::read(&bytes).map(Some)
}

/// `icons.stroke` of the theme in `file`; Denial's own without one.
fn stroke(file: &Path) -> Result<f64, String> {
    // What is wrong with the file, the theme's own reader says.
    let theme: Value = std::fs::metadata(file)
        .ok()
        .filter(|facts| facts.is_file() && facts.len() <= 1024 * 1024)
        .and_then(|_| std::fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    match &theme["icons"] {
        Value::Null => Ok(DENIAL_STROKE),
        Value::Object(icons) => match icons.get("stroke") {
            None => Ok(DENIAL_STROKE),
            Some(stroke) => stroke
                .as_f64()
                .filter(|stroke| STROKES.contains(stroke))
                .ok_or_else(|| "icons.stroke is not from 0.5 to 4".into()),
        },
        _ => Err("icons is not an object".into()),
    }
}

/// The family in use, and the one before it: a frame already built asks for
/// that one's drawings.
struct InUse {
    now: Option<Arc<IconFamily>>,
    before: Option<Arc<IconFamily>>,
}

fn in_use() -> MutexGuard<'static, InUse> {
    static IN_USE: Mutex<InUse> = Mutex::new(InUse {
        now: None,
        before: None,
    });
    IN_USE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The family of the theme in use; None draws Denial's own icons.
pub fn current() -> Option<Arc<IconFamily>> {
    in_use().now.clone()
}

/// The family `key` names, if it is in use or was just now.
pub fn by_key(key: u64) -> Option<Arc<IconFamily>> {
    let families = in_use();
    let mut both = [&families.now, &families.before].into_iter().flatten();
    both.find(|family| family.key == key).cloned()
}

/// Draws every icon from `family` from the next frame on, or Denial's own.
pub fn switch(family: Option<Arc<IconFamily>>) {
    let mut families = in_use();
    if families.now != family {
        families.before = std::mem::replace(&mut families.now, family);
    }
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
