//! A guard: a length the spec gives in the shell's logical pixels becomes
//! an app's own length through `denial_look::theme::shell_length` (or
//! `Metric::shell`) only, and goes back through `as_shell_length`. Taking
//! `APP_ZOOM` alone leaves out the reference App size, so Denial's App size
//! scales the length once more and it shows 1.25 times its spec. Counted,
//! outside comments: a `/` or `*` whose other side is `APP_ZOOM` on its
//! own, with or without a path.
//!
//! `ALLOWED` lists the files that take it alone for another reason, and why.

use std::path::{Path, PathBuf};

const ALLOWED: &[(&str, &str)] = &[
    (
        "libraries/denial-look/src/mobile.rs",
        "what the shell draws over a window, which follows the live App size, not the spec's",
    ),
    (
        "apps/tasks/src/app.rs",
        "the App size itself: the layer zoom over APP_ZOOM",
    ),
    (
        "apps/tasks/src/app/worker.rs",
        "the App size itself: the layer zoom over APP_ZOOM",
    ),
];

#[test]
fn spec_lengths_take_the_reference_app_size() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for top in ["apps", "libraries", "tools"] {
        collect(&root.join(top), &mut files);
    }
    let mut problems = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        if ALLOWED.iter().any(|(file, _)| *file == name) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if scales_by_app_zoom_alone(code(line)) {
                problems.push(format!("{name}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "spec lengths scaled by APP_ZOOM alone; use denial_look::theme::shell_length \
         or as_shell_length:\n{}",
        problems.join("\n")
    );
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && name != "tests" {
                collect(&path, files);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

/// The line without its `//` comment.
fn code(line: &str) -> &str {
    line.split_once("//").map_or(line, |(code, _)| code)
}

/// Whether some `/` or `*` in `line` takes `APP_ZOOM` and nothing else.
fn scales_by_app_zoom_alone(line: &str) -> bool {
    line.match_indices(['/', '*']).any(|(at, _)| {
        let other = line[at + 1..].trim_start();
        let (other, grouped) = match other.strip_prefix('(') {
            Some(inner) => (inner.trim_start(), true),
            None => (other, false),
        };
        let path_end = other
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(other.len());
        let (path, rest) = other.split_at(path_end);
        let named = path == "APP_ZOOM" || path.ends_with("::APP_ZOOM");
        let rest = rest.trim_start();
        let alone = if grouped {
            rest.starts_with(')')
        } else {
            !(rest.starts_with('*') || rest.starts_with('/'))
        };
        named && alone
    })
}

#[test]
fn the_guard_sees_what_it_should() {
    assert!(scales_by_app_zoom_alone("const A: f32 = 34.0 / APP_ZOOM;"));
    assert!(scales_by_app_zoom_alone("base: 21.0 / crate::APP_ZOOM,"));
    assert!(scales_by_app_zoom_alone("lp / denial_look::APP_ZOOM"));
    assert!(scales_by_app_zoom_alone("w / (super::APP_ZOOM)"));
    assert!(scales_by_app_zoom_alone(
        "\"touchLp\": round3(m.touch * APP_ZOOM),"
    ));
    assert!(scales_by_app_zoom_alone(
        "let lp = look.group_radius() * crate::APP_ZOOM;"
    ));
    assert!(!scales_by_app_zoom_alone(
        "lp / (APP_ZOOM * REFERENCE_APP_SCALE)"
    ));
    assert!(!scales_by_app_zoom_alone(
        "units * APP_ZOOM * REFERENCE_APP_SCALE"
    ));
    assert!(!scales_by_app_zoom_alone(
        "Surface::Layer => APP_ZOOM * apps_scale,"
    ));
    assert!(!scales_by_app_zoom_alone("x / APP_ZOOM_TABLE"));
    assert!(!scales_by_app_zoom_alone(code("ok // was 1.0 / APP_ZOOM")));
}
