//! What a row is called. The kernel's process name is cut to 15 bytes and Nix
//! wraps programs as `.foo-wrapped`, so a phone shows `.pocket-reader-` where
//! the program is `pocket-reader`. Prefer every other source to it.
use super::{
    Proc,
    desktop::{Catalog, Entry},
    windows::Window,
};
use std::path::Path;

/// Names that say how a program started, not what it is.
const LAUNCHERS: &[&str] = &["env", "sh", "bash", "dash", "zsh", "flatpak", "python3"];
/// The kernel keeps this many bytes of a process name.
const COMM: usize = 15;

/// A program's name without Nix's wrapper decorations: `.foo-wrapped`,
/// `..foo-wrapped-wrapped`, and a name the kernel cut inside the suffix.
pub(crate) fn unwrap(name: &str) -> &str {
    let mut s = name;
    loop {
        let before = s.len();
        s = s.trim_start_matches('.');
        s = s.strip_suffix("-wrapped").unwrap_or(s);
        if s.len() == before {
            return s;
        }
    }
}
/// The program a process runs: its executable where readable, else its
/// first argument. Never the truncated kernel name.
pub(crate) fn program(p: &Proc) -> Option<&str> {
    let exe = p
        .exe
        .as_deref()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .map(|s| s.trim_end_matches(" (deleted)"));
    let arg = || {
        let first = p.cmdline.first()?.split_whitespace().next()?;
        Path::new(first).file_name()?.to_str()
    };
    exe.or_else(arg)
        .map(unwrap)
        .filter(|s| !s.is_empty() && !LAUNCHERS.contains(s))
}
/// The kernel name with a wrapper's dot and a cut-off `-wrapped` removed.
fn comm(p: &Proc) -> &str {
    let name = p.name.as_str();
    if name.len() == COMM && name.starts_with('.') {
        let cut = (1.."-wrapped".len())
            .rev()
            .find_map(|n| name.strip_suffix(&"-wrapped"[..n]));
        return unwrap(cut.unwrap_or(name));
    }
    unwrap(name)
}
/// The app a systemd unit runs: `pocket-reader` for `pocket-reader.service`,
/// `org.chromium.Chromium` for `app-org.chromium.Chromium-8406.scope`.
/// None for a shell's scope (`denial-sh-15423-1.scope`).
pub(crate) fn unit_app(unit: &str) -> Option<&str> {
    let mut s = unit
        .strip_suffix(".service")
        .or_else(|| unit.strip_suffix(".scope"))?;
    let scope = unit.ends_with(".scope");
    if let Some(rest) = s.strip_prefix("app-").or_else(|| s.strip_prefix("denial-")) {
        s = rest;
    } else if scope {
        // Session and init scopes say nothing about one program.
        return None;
    }
    s = s.split('@').next().unwrap_or(s);
    // A scope ends in its launcher's PID and a counter.
    while let Some((head, tail)) = s.rsplit_once('-')
        && !tail.is_empty()
        && tail.bytes().all(|b| b.is_ascii_digit())
    {
        s = head;
    }
    (!s.is_empty() && !LAUNCHERS.contains(&s)).then_some(s)
}
/// The desktop entry for a process: by its window's or package's id, then by
/// the program it runs (an entry's `Exec`), then by its unit.
pub(crate) fn entry<'a>(
    catalog: &'a Catalog,
    p: &Proc,
    app_id: Option<&str>,
    unit: Option<&str>,
) -> Option<&'a Entry> {
    app_id
        .and_then(|id| catalog.get(id))
        .or_else(|| program(p).and_then(|s| catalog.get(s)))
        .or_else(|| catalog.get(&p.name))
        .or_else(|| unit.and_then(unit_app).and_then(|s| catalog.get(s)))
}
/// What an app calls itself: its desktop entry's name, else its window's
/// title.
pub(crate) fn label(entry: Option<&Entry>, window: Option<&Window>) -> Option<String> {
    entry.map(|e| e.name.clone()).or_else(|| {
        window
            .and_then(|w| w.title.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    })
}
/// An app's row: its desktop entry, its window's title, its unit, its
/// program, and only then what is left of the kernel's name.
pub(crate) fn app(
    entry: Option<&Entry>,
    p: &Proc,
    window: Option<&Window>,
    unit: Option<&str>,
) -> String {
    label(entry, window).unwrap_or_else(|| service(p, unit))
}
/// A service's or a system process's row: its unit, its program, then what
/// is left of the kernel's name.
pub(crate) fn service(p: &Proc, unit: Option<&str>) -> String {
    unit.and_then(unit_app)
        .or_else(|| program(p))
        .unwrap_or_else(|| comm(p))
        .to_owned()
}
#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
