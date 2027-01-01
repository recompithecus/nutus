use std::fs;
use std::path::PathBuf;
use std::process::Command;

use super::*;

const SHARED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/theme_icons");
const SHAPE: &str = r#"<svg viewBox="0 0 24 24"><path d="M1 1h2"/></svg>"#;

fn files(folder: &str) -> Vec<PathBuf> {
    let files = fs::read_dir(Path::new(SHARED).join(folder)).unwrap();
    let files: Vec<PathBuf> = files
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "svg"))
        .collect();
    assert!(!files.is_empty());
    files
}

/// A theme package of its own for one test.
struct Package(PathBuf);

impl Package {
    /// With the first `count` of the apps' meanings, whole.
    fn new(name: &str, count: usize) -> Self {
        let folder = format!("denial-look-icons-{}-{name}", std::process::id());
        let package = Self(std::env::temp_dir().join(folder));
        let _ = fs::remove_dir_all(&package.0);
        fs::create_dir_all(package.0.join("icons")).unwrap();
        for (meaning, paired) in MEANINGS.iter().take(count) {
            package.icon(meaning, SHAPE);
            if *paired {
                package.icon(&format!("{meaning}.on"), SHAPE);
            }
        }
        package
    }

    fn icon(&self, name: &str, svg: &str) {
        fs::write(self.0.join(format!("icons/{name}.svg")), svg).unwrap();
    }

    fn read(&self) -> Result<Option<IconFamily>, String> {
        IconFamily::parse(&self.0)
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_shared_folder_is_as_it_was_written() {
    let sums = Command::new("sha256sum")
        .args(["--check", "--strict", "--quiet", "SHA256SUMS"])
        .current_dir(SHARED)
        .status();
    assert!(sums.unwrap().success());
}

#[test]
fn every_good_file_gives_what_it_says() {
    for file in files("good") {
        let drawing = Drawing::read(&fs::read(&file).unwrap())
            .unwrap_or_else(|why| panic!("{}: {why}", file.display()));
        let expected = fs::read_to_string(file.with_extension("txt")).unwrap();
        let expected: Vec<&str> = expected.lines().collect();
        assert_eq!(drawing.lines(), expected, "{}", file.display());
    }
}

#[test]
fn every_bad_file_is_refused() {
    for file in files("bad") {
        let read = Drawing::read(&fs::read(&file).unwrap());
        assert!(read.is_err(), "{}", file.display());
    }
}

#[test]
fn a_blank_file_is_not_seen_and_a_good_one_is() {
    for (folder, seen) in [("blank", false), ("good", true)] {
        for file in files(folder) {
            let drawing = Drawing::read(&fs::read(&file).unwrap()).unwrap();
            for width in [*STROKES.start(), DENIAL_STROKE, *STROKES.end()] {
                assert_eq!(
                    drawing.is_seen(width),
                    seen,
                    "{} at {width}",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn a_file_cut_or_changed_anywhere_is_read_or_refused() {
    for file in files("good") {
        let svg = fs::read(&file).unwrap();
        for at in 0..svg.len() {
            let _ = Drawing::read(&svg[..at]).map(|drawing| drawing.is_seen(2.));
            for with in ["\"", "<", "é", "-", "e", ".", "\0"] {
                let changed = [&svg[..at], with.as_bytes(), &svg[at + 1..]].concat();
                let _ = Drawing::read(&changed).map(|drawing| drawing.is_seen(2.));
            }
        }
    }
}

#[test]
fn what_is_drawn_is_only_paths_in_the_theme_s_stroke() {
    let svg =
        r#"<svg viewBox="0 0 24 24" onload="a()"><circle cx="3" cy="3" r="2" opacity=".5"/></svg>"#;
    assert_eq!(
        Drawing::read(svg.as_bytes()).unwrap().svg(1.75),
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke-width="1.75" "#,
            r#"stroke-linecap="round" stroke-linejoin="round"><path fill="none" stroke="black" "#,
            r#"opacity="0.5" d="M 1 3 A 2 2 0 1 1 5 3 2 2 0 1 1 1 3 Z"/></svg>"#
        )
    );
}

#[test]
fn a_family_needs_four_fifths_of_what_the_apps_draw() {
    let least = (MEANINGS.len() * 4).div_ceil(5);
    assert!(Package::new("enough", least).read().unwrap().is_some());
    let why = Package::new("few", least - 1).read().unwrap_err();
    assert!(why.contains(&format!("{} of the", least - 1)), "{why}");
    assert_eq!(IconFamily::parse(Path::new("/nowhere")), Ok(None));
}

#[test]
fn a_bad_file_is_left_out_alone_and_half_a_pair_with_its_half() {
    let package = Package::new("parts", 1000);
    package.icon("search", "<svg>");
    let blank = fs::read_to_string(Path::new(SHARED).join("blank/transparent.svg")).unwrap();
    package.icon("delete", &blank);
    package.icon("favorite.on", &blank);
    package.icon("no-such-meaning", SHAPE);
    fs::remove_file(package.0.join("icons/pin.on.svg")).unwrap();
    let family = package.read().unwrap().unwrap();
    for absent in [
        "search",
        "delete",
        "pin",
        "favorite",
        "favorite.on",
        "no-such-meaning",
    ] {
        assert_eq!(family.svg(absent), None);
    }
    assert!(family.svg("close").is_some() && family.svg("retry").is_some());
}

#[test]
fn a_thousand_icons_are_the_most_whatever_is_beside_them() {
    let package = Package::new("many", 1000);
    let icons = package.0.join("icons");
    let first = package.read().unwrap().unwrap();
    let there = fs::read_dir(&icons).unwrap().count();
    let before = versions(&package.0);
    for file in 0..1500 {
        fs::write(icons.join(format!("note-{file}.txt")), "").unwrap();
    }
    fs::write(icons.join(".svg"), "").unwrap();
    // Other files change nothing: no count, and nothing to read again.
    assert!(before.is_ok() && versions(&package.0) == before);
    for file in there..MOST_FILES {
        package.icon(&format!("more-{file}"), SHAPE);
    }
    assert_eq!(package.read(), Ok(Some(first)));
    let full = versions(&package.0);
    assert_eq!(full.as_ref().map(BTreeMap::len), Ok(MOST_FILES));
    package.icon("one-more", SHAPE);
    let why = package.read().unwrap_err();
    assert!(why.contains("1000 icons"), "{why}");
    assert_eq!(versions(&package.0), Err(why));
    fs::remove_file(icons.join("one-more.svg")).unwrap();
    assert!(package.read().unwrap().is_some() && versions(&package.0) == full);
}

#[test]
fn the_walk_of_a_folder_ends() {
    let package = Package::new("crowd", 1000);
    let icons = package.0.join("icons");
    let before = versions(&package.0);
    let other = |file: usize| icons.join(format!("note-{file}"));
    for file in fs::read_dir(&icons).unwrap().count()..MOST_ENTRIES {
        fs::write(other(file), "").unwrap();
    }
    assert!(package.read().unwrap().is_some() && versions(&package.0) == before);
    fs::write(other(MOST_ENTRIES), "").unwrap();
    let why = package.read().unwrap_err();
    assert!(why.contains("10000 entries"), "{why}");
    assert_eq!(versions(&package.0), Err(why));
}

#[test]
fn a_pipe_is_not_opened_and_a_link_is_followed() {
    let package = Package::new("links", 1000);
    let icon = |name: &str| package.0.join(format!("icons/{name}.svg"));
    fs::rename(icon("close"), package.0.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(package.0.join("elsewhere"), icon("close")).unwrap();
    fs::remove_file(icon("search")).unwrap();
    let pipe = Command::new("mkfifo").arg(icon("search")).status();
    assert!(pipe.unwrap().success());
    let family = package.read().unwrap().unwrap();
    assert!(family.svg("close").is_some() && family.svg("search").is_none());
}

#[test]
fn icons_stroke_is_the_theme_s_else_denial_s() {
    let package = Package::new("stroke", 1000);
    let drawn = |theme: &str| {
        fs::write(package.0.join("theme.json"), theme).unwrap();
        let family = package.read()?.unwrap();
        let svg = family.svg("close").unwrap();
        let (_, after) = svg.split_once("stroke-width=\"").unwrap();
        Ok::<_, String>(after.split_once('"').unwrap().0.to_owned())
    };
    for (theme, stroke) in [
        ("{}", "2"),
        ("not json", "2"),
        (r#"{"icons": {}}"#, "2"),
        (r#"{"icons": {"stroke": 1.75}}"#, "1.75"),
        (r#"{"icons": {"stroke": 0.5}}"#, "0.5"),
        (r#"{"icons": {"stroke": 4}}"#, "4"),
    ] {
        assert_eq!(drawn(theme).as_deref(), Ok(stroke), "{theme}");
    }
    for bad in ["0.49", "4.1", "\"2\"", "null"] {
        let theme = format!(r#"{{"icons": {{"stroke": {bad}}}}}"#);
        assert!(drawn(&theme).is_err(), "{theme}");
    }
    assert!(drawn(r#"{"icons": 3}"#).is_err());
}

#[test]
fn a_switch_keeps_the_family_before_it_for_a_frame_already_built() {
    let package = Package::new("switch", 1000);
    switch(package.read().unwrap().map(Arc::new));
    let first = current().unwrap();
    // The same files again are the same family.
    switch(package.read().unwrap().map(Arc::new));
    assert!(Arc::ptr_eq(&current().unwrap(), &first));
    package.icon("close", &SHAPE.replace("h2", "h3"));
    switch(package.read().unwrap().map(Arc::new));
    assert_ne!(current().unwrap().key, first.key);
    assert_eq!(by_key(first.key).unwrap(), first);
    switch(None);
    assert_eq!(current(), None);
    assert_eq!(by_key(first.key), None);
}

#[test]
fn a_family_is_read_again_when_a_file_of_it_changed() {
    let package = Package::new("again", 1000);
    let of = |refused| super::of(Some(&package.0), refused);
    let first = of(false).unwrap();
    assert!(Arc::ptr_eq(&of(false).unwrap(), &first));
    package.icon("close", &SHAPE.replace("h2", "h3"));
    // A refused theme file leaves the icons as they were.
    assert!(Arc::ptr_eq(&of(true).unwrap(), &first));
    let second = of(false).unwrap();
    assert_ne!(second.key, first.key);
    fs::write(package.0.join("theme.json"), r#"{"icons": {"stroke": 1}}"#).unwrap();
    let thin = of(false).unwrap();
    assert!(thin.svg("close").unwrap().contains(r#"stroke-width="1""#));
    assert_eq!(super::of(None, false), None);
    // Nothing was read of it before: a refused one brings none.
    assert_eq!(of(true), None);
}

#[test]
fn a_name_is_drawn_with_on_only_as_a_pair() {
    assert!(is_drawn("close") && is_drawn("favorite") && is_drawn("favorite.on"));
    assert!(!is_drawn("close.on") && !is_drawn("nothing"));
}
