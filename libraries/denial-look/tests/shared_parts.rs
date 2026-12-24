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

/// Apps that still have copies of their own. The list only gets shorter.
const NOT_YET: [&str; 11] = [
    "camera", "clip", "files", "gallery", "markup", "packages", "polkit", "sensors", "settings",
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

/// A sheet asks for a PIN, or whether to remove something, so its text is
/// never a package's font: `denial_look_gpui::trusted` around it says so.
#[test]
fn a_sheet_is_in_the_trusted_font() {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps");
    let mut problems = Vec::new();
    for app in ["calls", "messages", "settings"] {
        let mut files = Vec::new();
        collect(&apps.join(app).join("src"), &mut files);
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            for (ix, line) in source.lines().enumerate() {
                if line.contains("modal_sheet(") && !line.contains("trusted(") {
                    problems.push(format!("{}:{}", file.display(), ix + 1));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
