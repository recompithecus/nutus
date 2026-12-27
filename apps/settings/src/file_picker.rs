//! The file picker apps use: which backend of
//! `org.freedesktop.impl.portal.FileChooser` xdg-desktop-portal routes an
//! app's Open and Save to. Settings > Apps > File picker shows and changes
//! it, through xdg-desktop-portal's own routing, `portals.conf(5)`.
//!
//! **Pickers.** Every installed portal backend whose `.portal` file lists
//! `org.freedesktop.impl.portal.FileChooser` in `Interfaces`, named by the
//! file (`gtk.portal` is `gtk`). xdg-desktop-portal reads them from
//! `$XDG_DATA_HOME`, then each of `$XDG_DATA_DIRS`, then its own data
//! folder, each under `xdg-desktop-portal/portals`, and keeps the first file
//! of a name; `$XDG_DESKTOP_PORTAL_DIR` replaces all of them. Settings
//! reads the same folders, and `/run/current-system/sw/share` and
//! `/usr/share` for that last one, which it cannot know.
//!
//! **The picker in use.** xdg-desktop-portal 1.21.1 and later read every
//! `portals.conf` it finds, highest precedence first: `$XDG_CONFIG_HOME`,
//! each of `$XDG_CONFIG_DIRS`, `/etc`, `$XDG_DATA_HOME`, each of
//! `$XDG_DATA_DIRS`, each under `xdg-desktop-portal`, where a folder's
//! file is `<desktop>-portals.conf` for the first desktop of
//! `$XDG_CURRENT_DESKTOP` that has one, else `portals.conf`. An interface
//! takes the first installed backend its own line names, else the one
//! `default` names, in the first file where either names one; then a
//! backend whose `UseIn` holds the desktop; then GTK.
//!
//! **Choosing** writes `org.freedesktop.impl.portal.FileChooser=<picker>;gtk`
//! (GTK after it, should the picker go away; `gtk` alone for GTK) in the
//! user's file, `$XDG_CONFIG_HOME/xdg-desktop-portal/<desktop>-portals.conf`
//! or the one that folder already has, and keeps the file's other lines.
//! The other interfaces fall through to the files below it. Then it
//! restarts xdg-desktop-portal's user unit, which reads the files only when
//! it starts. (Before 1.21.1, xdg-desktop-portal read the first file alone;
//! there this one line would stand for every interface.)

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const INTERFACE: &str = "org.freedesktop.impl.portal.FileChooser";
/// GTK's backend: the fallback every choice keeps, and xdg-desktop-portal's
/// last resort.
const GTK: &str = "gtk";
const SUBDIR: &str = "xdg-desktop-portal";
const PREFERRED: &str = "preferred";
const UNIT: &str = "xdg-desktop-portal.service";

/// A portal backend that serves FileChooser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picker {
    /// Its `.portal` file's name: what a `portals.conf` line says.
    pub id: String,
    /// How Settings shows it.
    pub name: String,
    /// The desktops its `UseIn` names, lowercase.
    use_in: Vec<String>,
}

/// The pickers installed, by name, and the one apps get.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pickers {
    pub installed: Vec<Picker>,
    /// The id of the picker in use; None when xdg-desktop-portal has none.
    pub current: Option<String>,
}

impl Pickers {
    pub fn current_name(&self) -> Option<&str> {
        let current = self.current.as_deref()?;
        self.installed
            .iter()
            .find(|picker| picker.id == current)
            .map(|picker| picker.name.as_str())
    }
}

/// Where xdg-desktop-portal looks, as this session's environment says.
#[derive(Clone, Debug)]
pub struct Places {
    /// `xdg-desktop-portal/portals` folders, first wins.
    pub portals: Vec<PathBuf>,
    /// `xdg-desktop-portal` folders with `portals.conf` files, highest
    /// precedence first; the first is the user's.
    pub configs: Vec<PathBuf>,
    /// `$XDG_CURRENT_DESKTOP`, lowercase.
    pub desktops: Vec<String>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let home = var("HOME").map(PathBuf::from).unwrap_or_default();
        let config_home =
            var("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        let data_home =
            var("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
        let list = |name: &str, default: &str| -> Vec<PathBuf> {
            var(name)
                .unwrap_or_else(|| default.to_owned())
                .split(':')
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from)
                .collect()
        };
        let config_dirs = list("XDG_CONFIG_DIRS", "/etc/xdg");
        let data_dirs = list("XDG_DATA_DIRS", "/usr/local/share:/usr/share");
        let portals = match var("XDG_DESKTOP_PORTAL_DIR") {
            Some(dir) => vec![PathBuf::from(dir)],
            None => std::iter::once(data_home.clone())
                .chain(data_dirs.iter().cloned())
                .chain(["/run/current-system/sw/share", "/usr/share"].map(PathBuf::from))
                .map(|dir| dir.join(SUBDIR).join("portals"))
                .collect(),
        };
        let configs = std::iter::once(config_home)
            .chain(config_dirs)
            .chain([PathBuf::from("/etc")])
            .chain([data_home])
            .chain(data_dirs)
            .chain([PathBuf::from("/usr/share")])
            .map(|dir| dir.join(SUBDIR))
            .collect();
        let desktops = var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .filter(|desktop| !desktop.is_empty())
            .map(str::to_ascii_lowercase)
            .collect();
        Self {
            portals: dedup(portals),
            configs: dedup(configs),
            desktops,
        }
    }
}

fn dedup(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = Vec::new();
    for path in paths {
        if !seen.contains(&path) {
            seen.push(path);
        }
    }
    seen
}

/// Reads the pickers and the one in use. Blocks on the file system.
pub fn read(places: &Places) -> Pickers {
    let installed = installed(&places.portals);
    let configs: Vec<Preferred> = places
        .configs
        .iter()
        .filter_map(|dir| config_in(dir, &places.desktops))
        .map(|(_, preferred)| preferred)
        .collect();
    let current = in_use(&configs, &installed, &places.desktops);
    Pickers { installed, current }
}

/// Every FileChooser backend in `folders`, the first file of a name
/// winning, by name.
fn installed(folders: &[PathBuf]) -> Vec<Picker> {
    let mut found: Vec<Picker> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        files.sort();
        for file in files {
            let Some(id) = file
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".portal"))
                .filter(|id| !id.is_empty())
            else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            let portal = group(&text, "portal");
            if seen.iter().any(|known| known == id) || !portal.contains_key("DBusName") {
                continue;
            }
            seen.push(id.to_owned());
            let interfaces = portal.get("Interfaces").map(|value| list(value));
            if !interfaces.is_some_and(|interfaces| interfaces.iter().any(|each| each == INTERFACE))
            {
                continue;
            }
            found.push(Picker {
                id: id.to_owned(),
                name: name(id),
                use_in: portal
                    .get("UseIn")
                    .map(|value| list(value))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|desktop| desktop.to_ascii_lowercase())
                    .collect(),
            });
        }
    }
    found.sort_by_key(|picker| picker.name.to_lowercase());
    found
}

/// How Settings names a backend: the known abbreviations as they are
/// written, any other name's words capitalised (`denial-files` is
/// "Denial Files").
pub fn name(id: &str) -> String {
    const KNOWN: &[(&str, &str)] = &[
        ("gtk", "GTK"),
        ("gnome", "GNOME"),
        ("kde", "KDE"),
        ("lxqt", "LXQt"),
        ("xapp", "XApp"),
        ("cosmic", "COSMIC"),
        ("wlr", "wlroots"),
    ];
    if let Some((_, known)) = KNOWN.iter().find(|(each, _)| *each == id) {
        return (*known).to_owned();
    }
    id.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A `portals.conf` file's `[preferred]` group: interface (or `default`)
/// to backends.
type Preferred = HashMap<String, Vec<String>>;

/// The file xdg-desktop-portal reads in `dir`, and its `[preferred]`
/// group: the first desktop's file with one, else `portals.conf`'s.
fn config_in(dir: &Path, desktops: &[String]) -> Option<(PathBuf, Preferred)> {
    desktops
        .iter()
        .map(|desktop| dir.join(format!("{desktop}-portals.conf")))
        .chain([dir.join("portals.conf")])
        .find_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let preferred: Preferred = group(&text, PREFERRED)
                .into_iter()
                .map(|(key, value)| (key, list(&value)))
                .collect();
            (!preferred.is_empty()).then_some((path, preferred))
        })
}

/// The picker xdg-desktop-portal routes FileChooser to.
fn in_use(configs: &[Preferred], installed: &[Picker], desktops: &[String]) -> Option<String> {
    let usable = |backends: &[String]| -> Option<String> {
        backends.iter().find_map(|backend| match backend.as_str() {
            "*" => installed.first().map(|picker| picker.id.clone()),
            id => installed
                .iter()
                .any(|picker| picker.id == id)
                .then(|| id.to_owned()),
        })
    };
    for preferred in configs {
        let own = preferred.get(INTERFACE);
        let none = |backends: Option<&Vec<String>>| {
            backends.is_some_and(|backends| backends.iter().any(|backend| backend == "none"))
        };
        if none(own.or(preferred.get("default"))) {
            return None;
        }
        if let Some(found) = own.and_then(|backends| usable(backends)) {
            return Some(found);
        }
        if let Some(found) = preferred
            .get("default")
            .and_then(|backends| usable(backends))
        {
            return Some(found);
        }
    }
    desktops
        .iter()
        .find_map(|desktop| {
            installed
                .iter()
                .find(|picker| picker.use_in.contains(desktop))
        })
        .or_else(|| installed.iter().find(|picker| picker.id == GTK))
        .map(|picker| picker.id.clone())
}

/// The keys and values of `[name]` in a key file.
fn group(text: &str, name: &str) -> HashMap<String, String> {
    let mut inside = false;
    let mut found = HashMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == format!("[{name}]");
        } else if inside
            && !line.starts_with('#')
            && let Some((key, value)) = line.split_once('=')
        {
            found
                .entry(key.trim().to_owned())
                .or_insert_with(|| value.trim().to_owned());
        }
    }
    found
}

/// A key file list: `a;b;` is a and b.
fn list(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|each| !each.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The line that routes FileChooser to `id`, GTK after it.
fn line_for(id: &str) -> String {
    if id == GTK {
        format!("{INTERFACE}={GTK}")
    } else {
        format!("{INTERFACE}={id};{GTK}")
    }
}

/// `text` with its `[preferred]` FileChooser line set to route to `id`;
/// every other line as it was.
pub fn with_choice(text: &str, id: &str) -> String {
    let line = line_for(id);
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut had_group = false;
    let mut written = false;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') {
            if inside && !written {
                out.push(line.clone());
                written = true;
            }
            inside = trimmed == format!("[{PREFERRED}]");
            had_group |= inside;
            out.push(raw.to_owned());
            continue;
        }
        let ours = inside
            && trimmed
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == INTERFACE);
        if ours {
            if !written {
                out.push(line.clone());
                written = true;
            }
            continue;
        }
        out.push(raw.to_owned());
    }
    if !written {
        if !had_group {
            out.push(format!("[{PREFERRED}]"));
        }
        out.push(line);
    }
    let mut joined = out.join("\n");
    joined.push('\n');
    joined
}

/// The user's file: the one xdg-desktop-portal reads in the user's folder,
/// or the first desktop's there (`portals.conf` without a desktop).
fn user_file(places: &Places) -> Option<PathBuf> {
    let dir = places.configs.first()?;
    if let Some((path, _)) = config_in(dir, &places.desktops) {
        return Some(path);
    }
    Some(match places.desktops.first() {
        Some(desktop) => dir.join(format!("{desktop}-portals.conf")),
        None => dir.join("portals.conf"),
    })
}

/// Routes FileChooser to `id` in the user's file. Blocks.
pub fn write(places: &Places, id: &str) -> io::Result<PathBuf> {
    let path = user_file(places).ok_or_else(|| io::Error::other("no configuration folder"))?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Whole or not at all: written beside it, then moved over it.
    let fresh = path.with_extension("conf.new");
    std::fs::write(&fresh, with_choice(&text, id))?;
    std::fs::rename(&fresh, &path)?;
    Ok(path)
}

/// Restarts xdg-desktop-portal with `systemctl` (the program named, for
/// tests), so it reads the files again. Blocks until systemd has.
pub fn restart(systemctl: &Path) -> io::Result<()> {
    let output = Command::new(systemctl)
        .args(["--user", "restart", UNIT])
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(io::Error::other(if said.is_empty() {
        format!("systemctl ended with {}", output.status)
    } else {
        said
    }))
}

/// Routes FileChooser to `id` and restarts xdg-desktop-portal. Blocks.
pub fn choose(places: &Places, id: &str) -> io::Result<()> {
    write(places, id)?;
    restart(Path::new("systemctl"))
}

#[cfg(test)]
#[path = "file_picker_tests.rs"]
mod tests;
