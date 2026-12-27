//! A guard: the lengths and state fills every app shares follow the theme, so
//! no app takes Denial's own values for them, the constants denial-look still
//! has. A constant is worked out when the app is built and cannot follow a
//! theme that changes while it is open.

use std::path::{Path, PathBuf};

/// Each constant, and what follows the theme in its place.
const INSTEAD: [(&str, &str); 9] = [
    ("INSET", "denial_look::gutter()"),
    ("KEYBOARD_GAP", "denial_look::gutter()"),
    ("CONTENT_EDGE", "denial_look::content_edge()"),
    ("ISLAND_GAP", "denial_look::island_gap()"),
    ("GROUP_HEIGHT", "denial_look::group_height()"),
    ("TOUCH", "denial_look::touch_size()"),
    ("PRESSED_FILL", "denial_look_gpui::pressed_fill(look)"),
    ("HOVER_FILL", "denial_look_gpui::hover_fill(look)"),
    ("CONTROL_FILL", "denial_look_gpui::control_fill(look)"),
];

#[test]
fn no_app_takes_a_shared_length_or_fill_as_a_constant() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for top in ["apps", "libraries"] {
        collect(&root.join(top), &mut files);
    }
    let own = root.join("libraries/denial-look");
    let mut problems = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(&own)) {
        let source = std::fs::read_to_string(file).unwrap();
        let name = file.strip_prefix(&root).unwrap().display();
        for (line, constant, instead) in uses(&source) {
            problems.push(format!("{name}:{line}: {constant}; take {instead}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                collect(&path, files);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            files.push(path);
        }
    }
}

/// The lines of `source` that name a constant outside a comment, but for a
/// test's: the test module ends the file.
fn uses(source: &str) -> Vec<(usize, &'static str, &'static str)> {
    let lines: Vec<&str> = source.lines().collect();
    let tests = lines.windows(2).position(|pair| {
        pair[0].starts_with("#[cfg(test)]")
            && pair[1].starts_with("mod ")
            && pair[1].trim_end().ends_with('{')
    });
    lines[..tests.unwrap_or(lines.len())]
        .iter()
        .map(|line| line.split("//").next().unwrap_or_default())
        .enumerate()
        .flat_map(|(ix, line)| {
            let words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
            words.filter_map(move |word| {
                let (constant, instead) = INSTEAD.iter().find(|(constant, _)| word == *constant)?;
                Some((ix + 1, *constant, *instead))
            })
        })
        .collect()
}

#[test]
fn the_guard_sees_what_it_should() {
    let lines = |source: &str| -> Vec<_> { uses(source).iter().map(|found| found.0).collect() };
    assert_eq!(
        lines("use denial_look::{INSET, Look};\n.gap(px(INSET))"),
        [1, 2]
    );
    assert_eq!(lines("mobile::TOUCH + 2.0 * denial_look::INSET"), [1, 1]);
    assert!(lines("// INSET as it was\nconst GESTURE_INSET: f32 = 1.0; TOUCH_SLOP").is_empty());
    assert!(lines("#[cfg(test)]\nmod tests {\n    INSET").is_empty());
    assert_eq!(lines("#[cfg(test)]\nuse x;\nINSET"), [3]);
}
