//! A guard: sizes, colours and durations come from denial-look's theme, not
//! from literals in the apps. Each file outside denial-look that draws, one
//! that names `gpui` or `denial_look`, may hold no more literals than the lists
//! in `literals/` allow it, one list for an app, and a file in none may hold none.
//!
//! What is listed is allowed because it is upstream's own drawing: a glyph's
//! size, a gap, a motion that the theme has no word for. It is not ours to
//! change, and a new one beside it is seen. After an upstream change brings
//! its own, port what has a word in the theme, and raise the line by the rest.
//!
//! `literals.allow` is an older list for all apps together. The branches below
//! this one still write in it, so it stays, and the higher count counts.
//!
//! A list may allow more than a file holds, because the branches hold different
//! versions of a file and meet in the fork's integration.
//! `the_lists_have_no_slack` tells what could be lowered:
//! `cargo test -p denial-look --test literals -- --ignored`.
//!
//! Counted, outside comments and test code: a colour (`0x` and six hex
//! digits), a length (`px(` and a number other than 0), a duration
//! (`from_millis(`, `from_secs(` or `from_secs_f32(` and a number), and a
//! constant that is only a number (`const NAME: f32 = 12.0;`, `u64` too).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};


#[test]
fn no_new_literal_sizes_colours_or_durations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let allowed = allowed();
    let mut problems = Vec::new();
    for (file, count) in count_tree(&root) {
        let limit = allowed.get(&file).copied().unwrap_or(0);
        if count > limit {
            problems.push(format!(
                "{file}: {count} literals, {limit} allowed; take a token from denial-look's theme"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Not a fault: what the list could be lowered to on this branch.
#[test]
#[ignore = "a list to read, not a fault"]
fn the_lists_have_no_slack() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let found = count_tree(&root);
    let mut slack = Vec::new();
    for (file, limit) in allowed() {
        let count = found.get(&file).copied().unwrap_or(0);
        if count < limit {
            slack.push(format!("{count} {file} ({limit} allowed)"));
        }
    }
    assert!(slack.is_empty(), "{}", slack.join("\n"));
}

/// The lists: one `COUNT PATH` a line, `#` for a comment.
fn allowed() -> BTreeMap<String, usize> {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let lists = std::fs::read_dir(tests.join("literals")).expect("the lists");
    let lists = lists.flatten().map(|entry| entry.path());
    let mut allowed = BTreeMap::new();
    for list in lists.chain([tests.join("literals.allow")]) {
        let list = std::fs::read_to_string(&list).expect("a list");
        let lines = list.lines().map(str::trim);
        for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let (count, file) = line.split_once(' ').expect("COUNT PATH");
            let count: usize = count.parse().expect("a count");
            let limit = allowed.entry(file.trim().to_owned()).or_insert(0);
            *limit = count.max(*limit);
        }
    }
    allowed
}

/// Each Rust file under `apps` and `libraries` that draws, but denial-look's
/// own, with how many literals it holds; files with none are left out.
fn count_tree(root: &Path) -> BTreeMap<String, usize> {
    let mut files = Vec::new();
    for top in ["apps", "libraries"] {
        collect(&root.join(top), &mut files);
    }
    files
        .into_iter()
        .filter_map(|path| {
            let name = path.strip_prefix(root).ok()?.to_string_lossy().into_owned();
            if name.starts_with("libraries/denial-look/") {
                return None;
            }
            let source = std::fs::read_to_string(&path).ok()?;
            // A service, a parser or a store has numbers of its own.
            if !["gpui", "denial_look"].iter().any(|name| source.contains(name)) {
                return None;
            }
            let count = count_source(&source);
            (count > 0).then_some((name, count))
        })
        .collect()
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && name != "tests" && !name.starts_with('.') {
                collect(&path, files);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            files.push(path);
        }
    }
}

/// The literals in one file, up to an inline test module: `#[cfg(test)]`
/// at the start of a line over a `mod … {`. A test module in a file of its
/// own (`mod tests;`) does not end the count.
fn count_source(source: &str) -> usize {
    let lines: Vec<&str> = source.lines().collect();
    let tests = lines.windows(2).position(|pair| {
        pair[0].starts_with("#[cfg(test)]")
            && pair[1].starts_with("mod ")
            && pair[1].trim_end().ends_with('{')
    });
    lines[..tests.unwrap_or(lines.len())]
        .iter()
        .map(|line| count_line(code(line)))
        .sum()
}

/// `line` without its comment.
fn code(line: &str) -> &str {
    match line.find("//") {
        Some(at) if !line[..at].contains('"') => &line[..at],
        _ => line,
    }
}

fn count_line(line: &str) -> usize {
    colours(line)
        + calls(line, "px(", true)
        + calls(line, "from_millis(", false)
        + calls(line, "from_secs(", false)
        + calls(line, "from_secs_f32(", false)
        + usize::from(number_constant(line))
}

/// `0x` and exactly six hex digits.
fn colours(line: &str) -> usize {
    line.match_indices("0x")
        .filter(|(at, _)| {
            let before = line[..*at].chars().next_back();
            let digits: String = line[at + 2..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit() || *c == '_')
                .collect();
            !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                && digits.len() == 6
                && !digits.contains('_')
        })
        .count()
}

/// `call` with a number as its whole argument; with `nonzero`, 0 is not
/// counted.
fn calls(line: &str, call: &str, nonzero: bool) -> usize {
    line.match_indices(call)
        .filter(|(at, _)| {
            let before = line[..*at].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                return false;
            }
            let rest = &line[at + call.len()..];
            let Some(close) = rest.find(')') else {
                return false;
            };
            match number(rest[..close].trim()) {
                Some(value) => !nonzero || value != 0.0,
                None => false,
            }
        })
        .count()
}

/// `[pub] const NAME: f32 = 12.0;`, or `u64`: a constant that is a number.
fn number_constant(line: &str) -> bool {
    let line = line.trim();
    let Some(at) = line.find("const ") else {
        return false;
    };
    let head = &line[..at];
    if !(head.is_empty() || head.starts_with("pub")) {
        return false;
    }
    let Some((kind, value)) = line[at..].split_once('=') else {
        return false;
    };
    (kind.contains(": f32") || kind.contains(": u64"))
        && number(value.trim().trim_end_matches(';').trim()).is_some()
}

fn number(text: &str) -> Option<f32> {
    let text = text.trim_end_matches("f32").trim_end_matches("_f32");
    let digits = text.strip_prefix('-').unwrap_or(text);
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '_'))
        .then(|| text.replace('_', "").parse().ok())
        .flatten()
}

#[test]
fn the_counter_sees_what_it_should() {
    assert_eq!(count_line(".px(px(16.)).gap(px(0.)).top(px(-4.0))"), 2);
    assert_eq!(count_line("let c = 0xD2453B; let mask = 0xFF_FFFF;"), 1);
    assert_eq!(count_line("Duration::from_millis(300); from_secs_f32(x)"), 1);
    assert_eq!(count_line("pub(super) const ROW_PAD: f32 = 16.0;"), 1);
    assert_eq!(count_line("const STAGGERED: usize = 12;"), 0);
    assert_eq!(count_line("const SHARE: f32 = 34.0 / APP_ZOOM;"), 0);
    assert_eq!(count_source("px(4.)\n#[cfg(test)]\nmod tests {\npx(9.)\n}"), 1);
    assert_eq!(count_source("#[cfg(test)]\nmod tests;\npx(4.)"), 1);
    assert_eq!(count_line(code("px(look.gap()) // was px(12.)")), 0);
}
