//! A guard: an app takes a control's fill together with the inks that read on
//! it (`denial_look_gpui::control`), and never puts an ink of the palette on
//! it by hand. A theme may fill a control with its own text colour.

use std::path::{Path, PathBuf};

/// A fill of the theme's taken without its inks, and what to take.
const BARE: [(&str, &str); 6] = [
    ("control_fill(", "control(look), or panel_fill(look)"),
    ("states.control", "control(look)"),
    ("states.pressed", "pressed_fill(look)"),
    ("states.hover", "hover_fill(look)"),
    ("states.selected", "selected_fill(look)"),
    ("states.veil", "veil_fill(look) or veiled"),
];

/// What is written on an element, or typed into it.
const WRITES: [&str; 5] = [
    ".text_size(",
    ".font_weight(",
    "icon(",
    "input.clone()",
    "search.clone()",
];

/// The palette's own inks, however an app writes them.
const INKS: [&str; 10] = [
    "palette.foreground",
    "palette.secondary",
    "palette.tertiary",
    "palette.error",
    "self.ink()",
    "self.ink2()",
    "self.ink3()",
    "kit.ink()",
    "kit.ink2()",
    "kit.ink3()",
];

/// What starts something that stands on a control: its fill, or a text field
/// that is given what leads it.
const STANDS: [&str; 3] = [".grounded(", "self.field(", ".boxed("];

/// What is not drawn from the theme here: Settings is, on the branch above this
/// one, `local/theme-look-settings`, which takes it out of this list.
const NOT_YET: &[&str] = &["apps/settings/"];

/// How far under a control's fill what stands on it is looked for.
const REACH: usize = 40;

#[test]
fn no_app_puts_an_ink_on_a_control_by_hand() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect(&root.join("apps"), &mut files);
    collect(&root.join("libraries/denial-markup-kit"), &mut files);
    let mut problems = Vec::new();
    for file in files {
        let name = file.strip_prefix(&root).unwrap().display().to_string();
        if NOT_YET.iter().any(|app| name.starts_with(app)) {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        for (line, what) in by_hand(&source) {
            problems.push(format!("{name}:{line}: {what}"));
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
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            files.push(path);
        }
    }
}

/// Whether the line opens more brackets than it closes.
fn open(line: &str) -> bool {
    line.matches('(').count() > line.matches(')').count()
}

/// Whether the line asks a ground for its ink, or takes it of the look a
/// ground gives, `Ground::look`, which is called `on` by custom.
fn reads(line: &str) -> bool {
    [".reads(", ".mark(", "on.palette."].iter().any(|read| line.contains(read))
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Whether something is written on the element whose fill is on the first of
/// `lines`, with no ink of the control's: it has the window's ink then.
fn inherits(lines: &[String]) -> bool {
    let element = lines[1..]
        .iter()
        .take(12)
        .take_while(|line| indent(line) >= indent(&lines[0]) && !line.contains(".bg("));
    let (mut written, mut inked) = (false, false);
    for line in element {
        written |= WRITES.iter().any(|write| line.contains(write));
        inked |= [".ink()", ".secondary()"].iter().any(|ink| line.contains(ink)) || reads(line);
    }
    written && !inked
}

/// The lines of `source` that take a fill without its inks, or put the
/// palette's on an element that stands on a control.
fn by_hand(source: &str) -> Vec<(usize, String)> {
    let code = |line: &str| line.split("//").next().unwrap_or_default().to_owned();
    let lines: Vec<String> = source.lines().map(code).collect();
    let mut found = Vec::new();
    for (ix, line) in lines.iter().enumerate() {
        for (fill, instead) in BARE {
            if line.contains(fill) {
                found.push((ix + 1, format!("{fill} take {instead}")));
            }
        }
        if line.contains(".bare())") && line.contains(".bg(") && inherits(&lines[ix..]) {
            let what = "written on a control's bare fill; use .grounded(control(look))";
            found.push((ix + 1, what.to_owned()));
        }
        if !STANDS.iter().any(|on| line.contains(on)) {
            continue;
        }
        // What is made for the field on the line before counts too.
        let led = line.contains("self.field(") && ix > 0 && lines[ix - 1].contains("icon(");
        if led && INKS.iter().any(|ink| lines[ix - 1].contains(ink)) && !reads(&lines[ix - 1]) {
            found.push((ix, "a field's glyph; take its ink of the control".to_owned()));
        }
        // The rest of the element: as far in as its fill, or further.
        let on_it = lines[ix..]
            .iter()
            .enumerate()
            .take(match line.contains(".grounded(") || open(line) {
                true => REACH,
                // The call ends on its line, and what is in it.
                false => 1,
            })
            .take_while(|(at, next)| *at == 0 || next.trim().is_empty() || indent(next) >= indent(line));
        for (at, next) in on_it {
            if let Some(ink) = INKS.iter().find(|ink| next.contains(*ink))
                && !reads(next)
            {
                let what = format!("{ink} on a control; take it of its ground");
                found.push((ix + at + 1, what));
            }
            if next.trim_end().ends_with(';') {
                break;
            }
        }
    }
    found
}

#[test]
fn the_guard_sees_a_pair_made_by_hand() {
    let lines = |source: &str| -> Vec<_> { by_hand(source).iter().map(|found| found.0).collect() };
    assert_eq!(lines("x\n.bg(control_fill(look))"), [2]);
    assert_eq!(lines("let fill = self.state(self.theme().states.control);"), [1]);
    let pair = "div()\n  .grounded(control(look))\n  .text_color(solid(look.palette.secondary))";
    assert_eq!(lines(pair), [3]);
    let good = "div()\n  .grounded(control(look))\n  .text_color(control(look).secondary())";
    assert!(lines(good).is_empty());
    let read = "  .grounded(ground)\n  .text_color(solid(ground.reads(look.palette.error)))";
    assert!(lines(read).is_empty());
    let bare = "div()\n  .bg(control(look).bare())\n  .text_size(px(14.))\n  .child(label)";
    assert_eq!(lines(bare), [2]);
    let track = "div()\n  .bg(control(look).bare())\n  .child(div().w(px(9.)))";
    assert!(lines(track).is_empty());
    let field = "self.field(\n  icon(Icon::Search, size, solid(self.look.palette.secondary)),";
    assert_eq!(lines(field), [2]);
    let under = ".child(self.field(div(), input))\n.child(self.body_text(detail, self.ink3()))";
    assert!(lines(under).is_empty());
    let glyph = "let glyph = icon(Icon::Search, size, self.ink3());\nself.field(glyph, input)";
    assert_eq!(lines(glyph), [1]);
    // What comes after the element stands on something else.
    let after = "  .grounded(control(look));\n  .text_color(solid(look.palette.secondary))";
    assert!(lines(after).is_empty());
}
