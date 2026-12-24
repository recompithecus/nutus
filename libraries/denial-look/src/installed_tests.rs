use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Installed, LARGEST, ids, is_id};
use crate::theme::{DENIAL, Theme};

/// Two theme folders, the user's before the system's, gone when dropped.
struct Folders {
    root: PathBuf,
    dirs: Vec<PathBuf>,
}

impl Folders {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("denial-look-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dirs = vec![root.join("user"), root.join("system")];
        dirs.iter().for_each(|dir| fs::create_dir_all(dir).unwrap());
        Self { root, dirs }
    }

    fn user(&self) -> PathBuf {
        self.dirs[0].join("dusk.json")
    }

    fn system(&self) -> PathBuf {
        self.dirs[1].join("dusk.json")
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// `dusk` with this gutter.
fn write(path: &Path, gutter: u32) {
    let apps = format!(r#"{{"space": {{"gutter": {gutter}}}}}"#);
    let file = format!(r#"{{"format": 1, "id": "dusk", "apps": {apps}}}"#);
    fs::write(path, file).unwrap();
}

fn dusk(installed: &mut Installed, folders: &Folders) -> Option<&'static Theme> {
    installed.find(&folders.dirs, "dusk")?.theme
}

fn gutter(theme: Option<&Theme>) -> Option<f32> {
    theme.map(|theme| theme.space.gutter.touch)
}

#[test]
fn the_first_folder_with_the_file_decides() {
    let folders = Folders::new("first");
    let mut installed = Installed::new();
    assert_eq!(dusk(&mut installed, &folders), None);
    write(&folders.system(), 9);
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(9.0));
    write(&folders.user(), 8);
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(8.0));
    // Deleted: the next folder's again, then none.
    fs::remove_file(folders.user()).unwrap();
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(9.0));
    fs::remove_file(folders.system()).unwrap();
    assert_eq!(dusk(&mut installed, &folders), None);
}

#[test]
fn a_package_s_folder_wins_over_the_file_beside_it() {
    let folders = Folders::new("package");
    let mut installed = Installed::new();
    write(&folders.user(), 8);
    let package = folders.dirs[0].join("dusk");
    fs::create_dir(&package).unwrap();
    // A folder with no theme in it is no package.
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(8.0));
    write(&package.join("theme.json"), 9);
    let found = installed.find(&folders.dirs, "dusk").unwrap();
    assert_eq!(gutter(found.theme), Some(9.0));
    assert_eq!(found.place.package, Some(package.clone()));
    // But not over an earlier data folder's file.
    let later = folders.dirs[1].join("dusk");
    fs::rename(&package, &later).unwrap();
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(8.0));
    fs::remove_file(folders.user()).unwrap();
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(9.0));
    assert_eq!(Vec::from_iter(ids(&folders.dirs)), ["dusk"]);
}

#[test]
fn a_theme_is_called_by_its_name_or_its_id() {
    let folders = Folders::new("name");
    let mut installed = Installed::new();
    let mut name = |file: &str| {
        fs::write(folders.user(), file).unwrap();
        installed
            .find(&folders.dirs, "dusk")
            .map(|found| found.name)
    };
    let dusk = r#"{"format": 1, "id": "dusk", "name": "Dusk", "shell": {}}"#;
    assert_eq!(name(dusk).as_deref(), Some("Dusk"));
    let unnamed = r#"{"format": 1, "id": "dusk", "apps": {}}"#;
    assert_eq!(name(unnamed).as_deref(), Some("dusk"));
    let wrong = r#"{"format": 1, "id": "dusk", "name": 3, "apps": {}}"#;
    assert_eq!(name(wrong).as_deref(), Some("dusk"), "the last good one's");
}

#[test]
fn a_bad_first_file_does_not_send_the_search_on() {
    let folders = Folders::new("bad-first");
    write(&folders.system(), 9);
    fs::write(folders.user(), "{").unwrap();
    assert_eq!(dusk(&mut Installed::new(), &folders), None);
}

#[test]
fn a_bad_edit_keeps_the_last_good_theme_until_the_file_goes() {
    let folders = Folders::new("last-good");
    let mut installed = Installed::new();
    write(&folders.user(), 8);
    let good = dusk(&mut installed, &folders).unwrap();
    for bad in ["", "{", r#"{"format": 2, "id": "dusk", "apps": {}}"#] {
        fs::write(folders.user(), bad).unwrap();
        for _ in 0..2 {
            let kept = dusk(&mut installed, &folders).unwrap();
            assert!(std::ptr::eq(kept, good), "{bad:?}");
        }
    }
    fs::remove_file(folders.user()).unwrap();
    assert_eq!(dusk(&mut installed, &folders), None);
    // Back, but still bad: what it was before it went does not count.
    fs::write(folders.user(), "{").unwrap();
    assert_eq!(dusk(&mut installed, &folders), None);
}

#[test]
fn a_file_without_a_section_for_apps_is_no_theme_here() {
    let folders = Folders::new("no-section");
    let mut installed = Installed::new();
    let shell_only = r#"{"format": 1, "id": "dusk", "shell": {}}"#;
    fs::write(folders.user(), shell_only).unwrap();
    write(&folders.system(), 9);
    assert_eq!(dusk(&mut installed, &folders), None);
    // An empty one is Denial's own values.
    fs::write(folders.user(), r#"{"format": 1, "id": "dusk", "apps": {}}"#).unwrap();
    let empty = dusk(&mut installed, &folders);
    assert_eq!(gutter(empty), Some(DENIAL.space.gutter.touch));
    // Taken out of a file in use, it is as deleted: no last good theme.
    fs::write(folders.user(), shell_only).unwrap();
    assert_eq!(dusk(&mut installed, &folders), None);
}

#[test]
fn the_same_values_are_the_same_theme() {
    let folders = Folders::new("same");
    let mut installed = Installed::new();
    write(&folders.user(), 8);
    let first = dusk(&mut installed, &folders).unwrap();
    // Other text, and a change that is only the shell's.
    fs::write(
        folders.user(),
        r#"{"id":"dusk","format":1,"shell":{"gutter":3},"apps":{"space":{"gutter":8.0}}}"#,
    )
    .unwrap();
    let again = dusk(&mut installed, &folders).unwrap();
    assert!(std::ptr::eq(first, again));
    write(&folders.user(), 9);
    dusk(&mut installed, &folders);
    write(&folders.user(), 8);
    let back = dusk(&mut installed, &folders).unwrap();
    assert!(std::ptr::eq(first, back));
    assert_eq!(installed.themes.len(), 2);
}

#[test]
fn a_file_through_symlinks_loads_and_one_too_large_does_not() {
    let folders = Folders::new("symlink");
    let store = folders.root.join("store.json");
    write(&store, 8);
    std::os::unix::fs::symlink(&store, folders.user()).unwrap();
    let mut installed = Installed::new();
    assert_eq!(gutter(dusk(&mut installed, &folders)), Some(8.0));

    let mut file = fs::read(&store).unwrap();
    file.resize(LARGEST as usize, b' ');
    fs::write(&store, &file).unwrap();
    assert!(dusk(&mut Installed::new(), &folders).is_some());
    file.push(b' ');
    fs::write(&store, &file).unwrap();
    assert!(dusk(&mut Installed::new(), &folders).is_none());
}

#[test]
fn an_id_has_at_most_64_characters_and_a_longer_one_is_listed() {
    let (most, longer) = ("a".repeat(64), "a".repeat(65));
    assert!(is_id(&most) && !is_id(&longer));
    let folders = Folders::new("long");
    for id in [&most, &longer] {
        let file = format!(r#"{{"format": 1, "id": "{id}", "apps": {{}}}}"#);
        fs::write(folders.dirs[0].join(format!("{id}.json")), file).unwrap();
    }
    let mut installed = Installed::new();
    assert!(installed.find(&folders.dirs, &longer).is_none());
    let every = installed.every(&folders.dirs);
    let listed: Vec<_> = every
        .iter()
        .map(|(id, found)| (id.len(), found.theme.is_some(), found.problem.as_deref()))
        .collect();
    let reason = "its file name is longer than 64 characters";
    assert_eq!(listed, [(64, true, None), (65, false, Some(reason))]);
}

#[test]
fn an_id_is_a_plain_name_and_never_denial_s() {
    for id in ["dusk", "design-language", "0", "4-up"] {
        assert!(is_id(id), "{id}");
    }
    for id in [
        "",
        "denial",
        "-dusk",
        "Dusk",
        "../dusk",
        "dusk.json",
        "dämmer",
    ] {
        assert!(!is_id(id), "{id}");
    }
    let folders = Folders::new("ids");
    for name in ["dusk.json", "denial.json", "Dawn.json", "notes.txt"] {
        fs::write(folders.dirs[1].join(name), "{}").unwrap();
    }
    write(&folders.user(), 8);
    assert_eq!(Vec::from_iter(ids(&folders.dirs)), ["dusk"]);
}

/// Counts what each test's own thread logs.
struct Lines;

thread_local!(static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        LINES.with_borrow_mut(|lines| lines.push(record.args().to_string()));
    }

    fn flush(&self) {}
}

#[test]
fn a_version_of_a_file_is_complained_about_once() {
    log::set_logger(&Lines).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let folders = Folders::new("log");
    let mut installed = Installed::new();
    let mut lines = |file: &str| {
        fs::write(folders.user(), file).unwrap();
        for _ in 0..3 {
            dusk(&mut installed, &folders);
        }
        LINES.take()
    };
    let unknown =
        lines(r#"{"format": 1, "id": "dusk", "apps": {"glow": 1, "space": {"mist": 2}}}"#);
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert!(
        unknown[0].ends_with("apps.glow, apps.space.mist"),
        "{unknown:?}"
    );
    for bad in ["{", r#"{"format": 1, "id": "dusk", "apps": null}"#] {
        let refused = lines(bad);
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("dusk.json is refused: "), "{refused:?}");
    }
    assert!(lines(r#"{"format": 1, "id": "dusk", "shell": {"glow": 1}}"#).is_empty());
}
