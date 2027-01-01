//! A guard: where a person unlocks, types a secret, allows or refuses
//! something, confirms what cannot be undone, or removes something with one
//! tap, no icon comes from a theme's files. Each place below draws its icons as `Icon::BuiltIn(&…)`, or all of
//! it within `built_in_icons`. A new such place is added here.

use std::path::Path;

/// Functions whose every icon is marked: the file, and how each starts.
const MARKED: [(&str, &str); 6] = [
    // Answer and refuse a call, and end it; the bar over other screens.
    ("apps/phone/src/calls/call.rs", "if live.ringing_here() {"),
    ("apps/phone/src/calls/call.rs", "let end = self.round("),
    ("apps/phone/src/calls/parts.rs", "fn dialog(&self, confirm: &Confirm"),
    ("apps/phone/src/messages/parts.rs", "fn dialog(&self, confirm: &Confirm"),
    // An alarm that rings, over the lock screen too.
    ("apps/clock/src/clock/ringing.rs", "let glyph = match alert.kind {"),
    // The password that opens the keyring.
    ("apps/polkit/src/dialog/keyring.rs", "fn head(&self, words: &Words)"),
];

/// Icons that are marked wherever the file draws them.
const NEVER_BARE: [(&str, &str); 1] = [("apps/phone/src/calls/call.rs", "Icon::HangUp")];

/// Buttons that remove or reset something at once, with no question after
/// them, and those that answer that question: the file, and the button's id.
const REMOVES: [(&str, &str); 14] = [
    ("apps/phone/src/calls/editor.rs", r#""remove-photo","#),
    ("apps/clock/src/clock/timers.rs", r#"format!("timer-del-{}""#),
    ("apps/clock/src/clock/timers.rs", r#"format!("timer-reset-{}""#),
    ("apps/clock/src/clock/stopwatch.rs", r#""sw-reset","#),
    ("apps/clock/src/clock/world.rs", r#"("rm-city", ix),"#),
    ("apps/settings/src/settings/environment.rs", r#"format!("environment-remove:{name}")"#),
    ("apps/settings/src/settings/power.rs", r#"format!("bypass-remove:{id}")"#),
    ("apps/settings/src/settings/input.rs", r#""keyboard-reset","#),
    ("apps/settings/src/settings/output_modes.rs", r#""output-discard","#),
    // Block asks, Unblock does not, and both are this button.
    ("apps/phone/src/messages/list.rs", "                \"block\",\n"),
    ("apps/files/src/files/sheet.rs", r#""del-confirm","#),
    ("apps/files/src/files/sheet.rs", r#""empty-confirm","#),
    ("libraries/denial-markup-kit/src/ui/options.rs", "Opt::Trash => ic("),
    ("libraries/denial-markup-kit/src/ui/popover.rs", "Row::Delete => (Glyph::Shared("),
];

/// The apps where every icon that says remove is known, and in them the
/// buttons that only lead to a question: the file, and how many it has.
const APPS: [&str; 4] = ["settings", "polkit", "phone", "clock"];
const ASKS: [(&str, usize); 8] = [
    ("apps/phone/src/calls/contacts.rs", 2),
    ("apps/phone/src/calls/editor.rs", 1),
    ("apps/phone/src/calls/recents.rs", 1),
    ("apps/phone/src/messages/list.rs", 1),
    ("apps/phone/src/messages/thread.rs", 1),
    ("apps/settings/src/settings/cursor.rs", 1),
    ("apps/settings/src/settings/plugins.rs", 1),
    ("apps/settings/src/settings/tones.rs", 1),
];

/// What wraps a whole page or dialog, in Settings: its dialogs, and the
/// pages of the lock, the fingerprints and the apps' permissions with their
/// bars and menus.
const WHOLE: [(&str, &str); 6] = [
    ("dialogs.rs", "built_in_icons(|| self.dialog_island("),
    ("layout.rs", "screen.draw(|| self.screen_parts("),
    ("layout.rs", "screen.draw(|| self.top_contents("),
    ("menu.rs", "self.screen.draw(|| self.menu_over("),
    ("screen.rs", r#"["security", "permissions", "remote-control", "location"]"#),
    (
        "screen.rs",
        "Screen::Fingers | Screen::Keyring | Screen::Ai(AiScreen::Add | AiScreen::Provider(_))",
    ),
];

/// Files that draw no shared icon, as they ask for a password or a yes.
const NONE: [&str; 3] = ["prompt.rs", "access.rs", "choice.rs"];

fn source(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{file}: {error}"))
}

/// From `start` to the end of its block or statement: where the indent is
/// back to what it was.
fn part<'a>(source: &'a str, start: &str) -> &'a str {
    let at = source.find(start).unwrap_or_else(|| panic!("no {start:?}"));
    let line = source[..at].rfind('\n').map_or(0, |end| end + 1);
    let indent = at - line - source[line..at].trim_start().len();
    let mut end = at;
    for text in source[at..].split_inclusive('\n') {
        end += text.len();
        let closes = text.trim_start().starts_with(['}', ')']);
        if end > at + text.len() && closes && text.len() - text.trim_start().len() <= indent {
            break;
        }
    }
    &source[at..end]
}

/// The icons in `source` that a theme may draw.
fn bare(source: &str) -> Vec<&str> {
    source
        .match_indices("Icon::")
        .filter(|(at, _)| !source[..*at].ends_with("BuiltIn(&"))
        .map(|(at, _)| source[at..].split(|c: char| !c.is_alphanumeric() && c != ':'))
        .filter_map(|mut words| words.next())
        .filter(|name| *name != "Icon::BuiltIn")
        .collect()
}

#[test]
fn what_guards_the_person_is_drawn_with_denial_s_own_icons() {
    for (file, start) in MARKED {
        let source = source(file);
        let part = part(&source, start);
        assert!(part.contains("Icon::BuiltIn(&"), "{file}: nothing in {start:?}");
        assert_eq!(bare(part), [""; 0], "{file}, in {start:?}");
    }
    for (file, icon) in NEVER_BARE {
        assert!(!bare(&source(file)).contains(&icon), "{file}: {icon}");
    }
    for (file, wrap) in WHOLE {
        let file = format!("apps/settings/src/settings/{file}");
        assert!(source(&file).contains(wrap), "{file} has no {wrap:?}");
    }
    let foot = source("apps/polkit/src/dialog/file_chooser/foot.rs");
    assert!(foot.contains("true => built_in_icons(glyph)"), "beside Replace");
    // Each is made in one place, the wrapped one, for every layout.
    for (file, made) in [
        ("dialogs.rs", "self.dialog_island("),
        ("layout.rs", "self.screen_parts("),
        ("layout.rs", "self.top_contents("),
        ("menu.rs", "self.menu_over("),
    ] {
        let file = format!("apps/settings/src/settings/{file}");
        assert_eq!(source(&file).matches(made).count(), 1, "{file}: {made}");
    }
    for file in NONE {
        let source = source(&format!("apps/polkit/src/dialog/{file}"));
        let drawn = source.contains("Icon::") || source.contains("icon(");
        assert!(!drawn || source.contains("built_in_icons"), "{file}");
    }
}

#[test]
fn what_removes_something_at_once_is_drawn_with_denial_s_own_icon() {
    for (file, id) in REMOVES {
        let source = source(file);
        let at = source.find(id).unwrap_or_else(|| panic!("{file}: no {id}"));
        let icon = source[at..].find("Icon::").map(|icon| &source[at + icon..]);
        assert!(icon.is_some_and(|icon| icon.starts_with("Icon::BuiltIn(&")), "{file}: {id}");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut folders: Vec<_> = APPS.iter().map(|app| root.join("apps").join(app).join("src")).collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let file = path.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
            let source = source(&file);
            let says = |icon: &&str| ["Icon::Delete", "Icon::Reset"].contains(icon);
            let found = bare(&source).into_iter().filter(says).count();
            let asks = ASKS.iter().find(|(asks, _)| *asks == file).map_or(0, |(_, count)| *count);
            assert_eq!(
                found, asks,
                "{file}: an icon that removes at once is Icon::BuiltIn; one that asks first is in ASKS"
            );
        }
    }
}

#[test]
fn the_guard_sees_what_it_should() {
    let source = "    fn a() {\n        x(Icon::Lock);\n    }\n    fn b() {\n        y(Icon::BuiltIn(&Icon::Key));\n    }\n";
    assert_eq!(bare(part(source, "fn a()")), ["Icon::Lock"]);
    assert_eq!(bare(part(source, "fn b()")), [""; 0]);
}
