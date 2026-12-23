//! Places (Recent, Home, the XDG folders that exist, GTK bookmarks, drives)
//! and the path from a place to a folder, the crumbs. Reading the files they
//! come from is [`read`]; the rest is pure.

use std::path::{Path, PathBuf};

/// Where the picker is: Recent, or a folder; or where a place goes: a
/// removable drive not mounted yet, which opening mounts (its UDisks2
/// object).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    Recent,
    Folder(PathBuf),
    Unmounted(String),
}

impl Location {
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Location::Recent | Location::Unmounted(_) => None,
            Location::Folder(path) => Some(path),
        }
    }
}

/// Which mark a place shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Recent,
    Home,
    Documents,
    Downloads,
    Music,
    Pictures,
    Videos,
    Folder,
    Device,
    Drive,
}

/// `places` with each removable drive after the device's storage: a
/// mounted one goes to its folder and says its free space; another mounts
/// when it is opened.
pub fn with_drives(mut places: Vec<Place>, drives: &[super::drives::Drive]) -> Vec<Place> {
    places.extend(drives.iter().map(|drive| {
        Place {
            location: match &drive.mount {
                Some(mount) => Location::Folder(mount.clone()),
                None => Location::Unmounted(drive.object.clone()),
            },
            name: drive.name.clone(),
            symbol: Symbol::Drive,
            group: Group::Drives,
            value: drive
                .free
                .map(|free| format!("{} free", super::fs::size_words(free)))
                .unwrap_or_default(),
        }
    }));
    places
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Places,
    Bookmarks,
    Drives,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub location: Location,
    pub name: String,
    pub symbol: Symbol,
    pub group: Group,
    /// A drive's free space ("544 GB free").
    pub value: String,
}

impl Place {
    fn folder(path: PathBuf, name: &str, symbol: Symbol, group: Group) -> Self {
        Self {
            location: Location::Folder(path),
            name: name.to_owned(),
            symbol,
            group,
            value: String::new(),
        }
    }
}

/// The XDG folders the picker lists, in its order, with the key
/// `user-dirs.dirs` names each by and the folder under Home it defaults to.
const XDG: [(&str, &str, Symbol); 5] = [
    ("XDG_DOCUMENTS_DIR", "Documents", Symbol::Documents),
    ("XDG_DOWNLOAD_DIR", "Downloads", Symbol::Downloads),
    ("XDG_MUSIC_DIR", "Music", Symbol::Music),
    ("XDG_PICTURES_DIR", "Pictures", Symbol::Pictures),
    ("XDG_VIDEOS_DIR", "Videos", Symbol::Videos),
];

/// What the places are made from, as read from the files.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME`, where the two files below are.
    pub config: PathBuf,
    /// `user-dirs.dirs`, when there is one.
    pub user_dirs: Option<String>,
    /// `gtk-3.0/bookmarks`, when there is one.
    pub bookmarks: Option<String>,
    /// The name of the device's own storage: "Phone storage" on a phone.
    pub device: String,
    /// Free bytes on the device's own storage.
    pub device_free: Option<u64>,
}

/// The XDG folder for each of [`XDG`]'s keys, as `user-dirs.dirs` names it,
/// else its default under Home. A folder set to Home itself is turned off.
pub fn xdg_folders(home: &Path, user_dirs: Option<&str>) -> Vec<(PathBuf, &'static str, Symbol)> {
    XDG.iter()
        .filter_map(|(key, name, glyph)| {
            // No file, or a file that leaves the key out: the default.
            let path = user_dirs
                .and_then(|text| user_dir(text, key, home))
                .unwrap_or_else(|| home.join(name));
            (path != home).then_some((path, *name, *glyph))
        })
        .collect()
}

/// `KEY="$HOME/Folder"` or `KEY="/abs/path"` in `user-dirs.dirs`.
fn user_dir(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let value = line
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?
            .trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        if let Some(rest) = value.strip_prefix("$HOME") {
            let rest = rest.trim_start_matches('/');
            Some(if rest.is_empty() {
                home.to_path_buf()
            } else {
                home.join(rest)
            })
        } else {
            value.starts_with('/').then(|| PathBuf::from(value))
        }
    })
}

/// The GTK bookmarks: one `file://` URI a line, a label after a space.
/// Others (network places) are left out.
pub fn bookmarks(text: &str) -> Vec<(PathBuf, String)> {
    text.lines()
        .filter_map(|line| {
            let (uri, label) = match line.trim().split_once(' ') {
                Some((uri, label)) => (uri, Some(label.trim())),
                None => (line.trim(), None),
            };
            let path = PathBuf::from(unescape(uri.strip_prefix("file://")?)?);
            if !path.is_absolute() {
                return None;
            }
            let name = label
                .filter(|label| !label.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "/".to_owned());
            Some((path, name))
        })
        .collect()
}

/// `text` with its `%XX` escapes decoded; nothing when it is not UTF-8.
fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Every place, in the picker's order; `exists` says which folders are
/// there.
pub fn places(sources: &Sources, exists: impl Fn(&Path) -> bool) -> Vec<Place> {
    let home = &sources.home;
    let mut out = vec![
        Place {
            location: Location::Recent,
            name: "Recent".to_owned(),
            symbol: Symbol::Recent,
            group: Group::Places,
            value: String::new(),
        },
        Place::folder(home.clone(), "Home", Symbol::Home, Group::Places),
    ];
    for (path, name, glyph) in xdg_folders(home, sources.user_dirs.as_deref()) {
        if exists(&path) {
            out.push(Place::folder(path, name, glyph, Group::Places));
        }
    }
    for (path, name) in sources
        .bookmarks
        .as_deref()
        .map(bookmarks)
        .unwrap_or_default()
    {
        if exists(&path) {
            out.push(Place::folder(path, &name, Symbol::Folder, Group::Bookmarks));
        }
    }
    let mut device = Place::folder(
        PathBuf::from("/"),
        &sources.device,
        Symbol::Device,
        Group::Drives,
    );
    if let Some(free) = sources.device_free {
        device.value = format!("{} free", super::fs::size_words(free));
    }
    out.push(device);
    out
}

/// The place a folder is under: the deepest place that holds it. Recent and
/// bookmarks are shortcuts, never roots.
pub fn place_of<'a>(places: &'a [Place], path: &Path) -> Option<&'a Place> {
    places
        .iter()
        .filter(|place| place.group != Group::Bookmarks)
        .filter_map(|place| Some((place, place.location.folder()?)))
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.components().count())
        .map(|(place, _)| place)
}

/// One crumb: a folder's name and where it goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub name: String,
    pub location: Location,
    /// The first crumb: the place, which opens the places on one pane.
    pub place: bool,
}

/// The crumbs from the place that holds `location` to it.
pub fn crumbs(places: &[Place], location: &Location) -> Vec<Crumb> {
    let path = match location {
        Location::Recent | Location::Unmounted(_) => {
            let name = places
                .iter()
                .find(|place| place.location == *location)
                .map_or_else(|| "Recent".to_owned(), |place| place.name.clone());
            return vec![Crumb {
                name,
                location: location.clone(),
                place: true,
            }];
        }
        Location::Folder(path) => path,
    };
    let Some(place) = place_of(places, path) else {
        return vec![Crumb {
            name: path.to_string_lossy().into_owned(),
            location: location.clone(),
            place: true,
        }];
    };
    let root = place.location.folder().unwrap_or(Path::new("/"));
    let mut out = vec![Crumb {
        name: place.name.clone(),
        location: place.location.clone(),
        place: true,
    }];
    let mut at = root.to_path_buf();
    for part in path
        .strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
    {
        at.push(part);
        out.push(Crumb {
            name: part.as_os_str().to_string_lossy().into_owned(),
            location: Location::Folder(at.clone()),
            place: false,
        });
    }
    out
}

/// The name a folder shows as: a place's own at its root ("Home"), else
/// its last part.
pub fn folder_name(places: &[Place], location: &Location) -> String {
    crumbs(places, location)
        .pop()
        .map(|crumb| crumb.name)
        .unwrap_or_default()
}

/// Reads what the places come from: `$HOME`, `$XDG_CONFIG_HOME` (or
/// `~/.config`)'s `user-dirs.dirs` and `gtk-3.0/bookmarks`, and the root's
/// free space. Blocks briefly; small files.
pub fn read(device: &str) -> Sources {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/"));
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|config| config.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    Sources {
        user_dirs: std::fs::read_to_string(config.join("user-dirs.dirs")).ok(),
        bookmarks: std::fs::read_to_string(config.join("gtk-3.0/bookmarks")).ok(),
        device: device.to_owned(),
        device_free: free_bytes(Path::new("/")),
        home,
        config,
    }
}

/// The bytes an unprivileged user can still write on the filesystem of
/// `path`.
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `stat` is plain data statvfs fills; the path is a valid C
    // string for the call.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut stat) != 0 {
            return None;
        }
        Some(stat.f_bavail as u64 * stat.f_frsize as u64)
    }
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
