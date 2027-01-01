//! A guard: the apps draw what they share, labels, lines, the accent, tab
//! bars and glass, from `denial_look_gpui::parts` and its surfaces, so that a
//! theme changes all of them. An app that draws its own copy fails here.

use std::path::{Path, PathBuf};

/// What an app's own copy is made of, and the shared part in its place.
const INSTEAD: [(&str, &str); 7] = [
    ("look.accent)", "parts::action, place, own, unread, mark_fill or Choice"),
    ("look.accent;", "parts::action, place, own, mark_fill, Choice or switch_on"),
    ("look.on_accent", "parts::ink_on"),
    ("look.accent_text", "parts::mark_ink or tint"),
    ("palette.separator", "parts::divider or divider_ink"),
    ("bar_fill(", "parts::tab_bar or a glass island"),
    (").to_uppercase())", "parts::label"),
];

/// Apps that still have copies of their own. The list only gets shorter. The
/// quota widget stays: it draws its picture without GPUI, which the parts are of.
const NOT_YET: [&str; 13] = [
    "quota-widget",
    "calculator", "camera", "clip", "files", "gallery", "markup", "packages", "polkit", "sensors", "settings",
    "tasks", "vector5",
];

#[test]
fn no_app_draws_its_own_copy_of_a_shared_part() {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps");
    let mut problems = Vec::new();
    for app in std::fs::read_dir(&apps).unwrap().flatten() {
        let name = app.file_name().to_string_lossy().into_owned();
        if NOT_YET.contains(&name.as_str()) {
            continue;
        }
        let mut files = Vec::new();
        collect(&app.path().join("src"), &mut files);
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            let file = file.strip_prefix(&apps).unwrap().display();
            for (line, copy, instead) in copies(&source) {
                problems.push(format!("{file}:{line}: {copy} take {instead}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
}

/// The lines of `source` with a copy, comments left out.
fn copies(source: &str) -> Vec<(usize, &'static str, &'static str)> {
    let code = |line: &str| line.split("//").next().unwrap_or_default().to_owned();
    let lines = source.lines().map(code).enumerate();
    lines
        .flat_map(|(ix, line)| {
            INSTEAD
                .iter()
                .filter(move |(copy, _)| line.contains(copy))
                .map(move |(copy, instead)| (ix + 1, *copy, *instead))
        })
        .collect()
}

#[test]
fn the_guard_sees_a_copy() {
    let lines = |source: &str| -> Vec<_> { copies(source).iter().map(|found| found.0).collect() };
    assert_eq!(lines("x\n.bg(solid(self.look.accent))"), [2]);
    assert_eq!(lines(".child(tr(\"Local time\").to_uppercase()),"), [1]);
    assert!(lines("// look.accent)\n.bg(solid(action(&look)))").is_empty());
}

/// Dialogs and sheets that only show something, or pick what can be picked
/// again. One that asks for a secret, or whether to allow or remove something,
/// does not belong here.
const SHOWS_ONLY: [&str; 14] = [
    // What the camera does; its text is the trusted font throughout.
    "apps/camera/src/camera/settings.rs",
    // The alarm's time, tone and days; its Delete and Save are wrapped.
    "apps/clock/src/clock/alarms.rs",
    "apps/clock/src/clock/world.rs",
    // Which sound plays, and what kind of number one is.
    "apps/clock/src/clock/tones.rs",
    "apps/phone/src/calls/editor.rs",
    "apps/files/src/files/preview.rs",
    // The file picker is drawn as the theme has it.
    "apps/polkit/src/dialog/file_chooser/drawer.rs",
    // What is done from these is asked again in `dialogs.rs`.
    "apps/tasks/src/app/menus.rs",
    "apps/tasks/src/app/sheets.rs",
    "apps/tasks/src/app/tune.rs",
    "apps/vector5/src/tray.rs",
    "libraries/denial-look-gpui/src/lib.rs",
    "libraries/denial-look-gpui/src/parts.rs",
    "libraries/denial-markup-kit/src/ui/popover.rs",
];

/// Whose dialogs are not in it here: Settings' are, on the branch above this
/// one, `local/theme-look-settings`, which takes it out of this list.
const NOT_TRUSTED_YET: &[&str] = &["apps/settings/"];

/// A dialog's text is never a package's font, whose "Cancel" may be drawn as
/// "Delete": `denial_look_gpui::trusted` around its surface says so.
#[test]
fn a_dialog_is_in_the_trusted_font() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for top in ["apps", "libraries"] {
        for part in std::fs::read_dir(root.join(top)).unwrap().flatten() {
            collect(&part.path().join("src"), &mut files);
        }
    }
    let mut problems = Vec::new();
    for file in files {
        let name = file.strip_prefix(&root).unwrap().display().to_string();
        let not_yet = NOT_TRUSTED_YET.iter().any(|app| name.starts_with(app));
        if not_yet || SHOWS_ONLY.contains(&name.as_str()) {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        for (ix, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            let surface = code.contains("modal_sheet(") || code.contains("modal_island(");
            if surface && !code.contains("trusted(") {
                problems.push(format!("{name}:{}", ix + 1));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// What an app has that asks for a secret, or whether to allow, remove or
/// answer something.
const DECIDES: [&str; 4] = ["trusted(", "set_secret(", "DESTRUCTIVE", "modal_sheet("];

/// GPUI looks through every font a process gave it for a character the first
/// lacks, so an app with anything to decide in it takes no package's fonts at
/// all: `Faces::Installed` in each of its `ui_font` calls.
#[test]
fn an_app_with_anything_to_decide_takes_the_system_s_fonts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut problems = Vec::new();
    for top in ["apps", "libraries"] {
        for part in std::fs::read_dir(root.join(top)).unwrap().flatten() {
            let name = part.file_name().to_string_lossy().into_owned();
            let mut files = Vec::new();
            collect(&part.path().join("src"), &mut files);
            let read = |file: &PathBuf| std::fs::read_to_string(file).unwrap();
            let sources: Vec<_> = files.iter().map(read).collect();
            let has = |word: &str| sources.iter().any(|source| source.contains(word));
            let decides = DECIDES.into_iter().find(|word| has(word));
            // The library offers the choice; it does not make it.
            if name != "denial-look-gpui" && has("Faces::Packages") && decides.is_some() {
                problems.push(format!("{name}: {}", decides.unwrap_or_default()));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
