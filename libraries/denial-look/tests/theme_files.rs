//! A theme as a file, as an app meets it: `Look::load` takes it, and
//! `SettingsWatch` says when to load again.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use std::thread::ThreadId;
use std::time::Duration;

use async_io::{Timer, block_on};
use denial_look::theme::{self, DENIAL};
use denial_look::themes::{self, Source};
use denial_look::{Appearance, Look, SettingsWatch};

/// A home of its own for one test at a time: the folders come from the
/// environment, which is the whole process's.
struct Home {
    root: PathBuf,
    id: String,
    _alone: MutexGuard<'static, ()>,
}

impl Home {
    /// The settings name the theme `id`, which has no file yet, nor the
    /// folder for one.
    fn new(id: &str) -> Self {
        static ALONE: Mutex<()> = Mutex::new(());
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let root =
            std::env::temp_dir().join(format!("denial-look-home-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["run/denial", "data", "system"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for (name, folder) in [
            ("HOME", ""),
            ("XDG_RUNTIME_DIR", "run"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_STATE_HOME", "state"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_DATA_DIRS", "system"),
        ] {
            // SAFETY: the tests here run one at a time, and each ends with
            // no thread of its own left.
            unsafe { std::env::set_var(name, root.join(folder)) };
        }
        let home = Self {
            root,
            id: id.to_owned(),
            _alone: alone,
        };
        home.choose(id);
        home
    }

    fn choose(&self, id: &str) {
        let settings = format!(r#"{{"appearance": {{"theme": "{id}"}}}}"#);
        replace(&self.root.join("run/denial/settings.json"), &settings);
    }

    fn folder(&self, data: &str) -> PathBuf {
        self.root.join(data).join("denial/themes")
    }

    fn file(&self) -> PathBuf {
        self.folder("data").join(format!("{}.json", self.id))
    }

    /// The theme with this gutter.
    fn theme(&self, gutter: u32) -> String {
        format!(
            r#"{{"format": 1, "id": "{}", "apps": {{"space": {{"gutter": {gutter}}}}}}}"#,
            self.id
        )
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Written beside `path` and renamed over it, as Denial writes.
fn replace(path: &Path, content: &str) {
    let beside = path.with_extension("new");
    fs::write(&beside, content).unwrap();
    fs::rename(beside, path).unwrap();
}

/// An open app: its look, loaded again on each change.
struct App {
    watch: SettingsWatch,
    look: Look,
}

impl App {
    fn open() -> Self {
        let look = Look::load();
        let watch = SettingsWatch::new().unwrap();
        Self { watch, look }
    }

    /// Whether a change arrives within `patience`.
    fn changes(&mut self, patience: Duration) -> bool {
        let changed = block_on(async {
            let mut changed = pin!(self.watch.changed());
            let mut late = pin!(Timer::after(patience));
            std::future::poll_fn(|cx| match changed.as_mut().poll(cx) {
                Poll::Ready(result) => Poll::Ready(result.map(|()| true)),
                Poll::Pending => late.as_mut().poll(cx).map(|_| Ok(false)),
            })
            .await
        });
        changed.unwrap()
    }

    /// The gutter after the next change.
    #[track_caller]
    fn next_gutter(&mut self) -> f32 {
        assert!(self.changes(Duration::from_secs(5)), "no change arrived");
        self.look = Look::load();
        self.look.theme.space.gutter.touch
    }

    #[track_caller]
    fn stays(&mut self) {
        assert!(
            !self.changes(Duration::from_millis(150)),
            "a change arrived"
        );
    }
}

#[test]
fn an_open_app_follows_its_theme_s_file() {
    let home = Home::new("live");
    fs::create_dir_all(home.folder("data")).unwrap();
    let mut app = App::open();
    assert_eq!(app.look.theme, &DENIAL);

    fs::write(home.file(), home.theme(8)).unwrap();
    assert_eq!(app.next_gutter(), 8.0);
    assert_eq!(app.look.theme.id, "live");
    replace(&home.file(), &home.theme(9));
    assert_eq!(app.next_gutter(), 9.0);
    fs::write(home.file(), home.theme(10)).unwrap();
    assert_eq!(app.next_gutter(), 10.0);

    // A bad edit changes nothing; mending it does.
    fs::write(home.file(), "{").unwrap();
    app.stays();
    fs::write(home.file(), home.theme(11)).unwrap();
    assert_eq!(app.next_gutter(), 11.0);

    fs::remove_file(home.file()).unwrap();
    assert_eq!(app.next_gutter(), DENIAL.space.gutter.touch);
    assert_eq!(app.look.theme.id, "denial");
}

#[test]
fn nothing_changed_is_no_event() {
    let home = Home::new("still");
    fs::create_dir_all(home.folder("data")).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    let mut app = App::open();
    app.stays();
    // The same file again, the shell's section only, and another theme.
    replace(&home.file(), &home.theme(8));
    app.stays();
    let shell = home
        .theme(8)
        .replace("\"apps\"", "\"shell\": {\"gutter\": 1}, \"apps\"");
    replace(&home.file(), &shell);
    app.stays();
    let other = home.theme(9).replace("still", "other");
    fs::write(home.folder("data").join("other.json"), other).unwrap();
    app.stays();
}

#[test]
fn a_themes_folder_made_later_is_followed() {
    let home = Home::new("later");
    // Not even the data folder is there.
    fs::remove_dir(home.root.join("data")).unwrap();
    let mut app = App::open();
    fs::create_dir_all(home.folder("data")).unwrap();
    app.stays();
    replace(&home.file(), &home.theme(8));
    assert_eq!(app.next_gutter(), 8.0);

    // Taken away whole and put back, the file inside.
    let away = home.root.join("away");
    fs::rename(home.root.join("data/denial"), &away).unwrap();
    assert_eq!(app.next_gutter(), DENIAL.space.gutter.touch);
    fs::rename(&away, home.root.join("data/denial")).unwrap();
    assert_eq!(app.next_gutter(), 8.0);
    fs::write(home.file(), home.theme(9)).unwrap();
    assert_eq!(app.next_gutter(), 9.0);
}

#[test]
fn a_theme_behind_a_symlink_is_followed_to_where_it_is_replaced() {
    use std::os::unix::fs::symlink;
    let home = Home::new("linked");
    let generation = |name: &str, gutter| {
        let folder = home.root.join(name).join("denial/themes");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("linked.json"), home.theme(gutter)).unwrap();
        home.root.join(name)
    };
    let (first, second, third) = (
        generation("one", 8),
        generation("two", 9),
        generation("three", 10),
    );
    // A link to the file, replaced by another.
    fs::create_dir_all(home.folder("data")).unwrap();
    let mut app = App::open();
    symlink(first.join("denial/themes/linked.json"), home.file()).unwrap();
    assert_eq!(app.next_gutter(), 8.0);
    let beside = home.root.join("beside");
    symlink(second.join("denial/themes/linked.json"), &beside).unwrap();
    fs::rename(&beside, home.file()).unwrap();
    assert_eq!(app.next_gutter(), 9.0);

    // The data folder a link, as a profile is, and turned elsewhere: seen
    // only once the settings change, and followed there from then on.
    fs::remove_dir_all(home.root.join("data")).unwrap();
    fs::remove_dir(home.root.join("system")).unwrap();
    symlink(&first, home.root.join("system")).unwrap();
    assert!(app.changes(Duration::from_secs(5)));
    while app.changes(Duration::from_millis(150)) {}
    let mut app = App::open();
    assert_eq!(app.look.theme.space.gutter.touch, 8.0);
    app.stays();
    symlink(&third, &beside).unwrap();
    fs::rename(&beside, home.root.join("system")).unwrap();
    app.stays();
    home.choose("linked");
    assert_eq!(app.next_gutter(), 10.0);
    fs::write(third.join("denial/themes/linked.json"), home.theme(11)).unwrap();
    assert_eq!(app.next_gutter(), 11.0);
}

#[test]
fn choosing_a_theme_follows_its_file_and_a_picker_finds_it() {
    let home = Home::new("chosen");
    fs::create_dir_all(home.folder("system")).unwrap();
    let system = home.folder("system").join("chosen.json");
    fs::write(&system, home.theme(8)).unwrap();
    home.choose("denial");
    let mut app = App::open();
    assert_eq!(app.look.theme, &DENIAL);
    assert!(theme::themes().any(|theme| theme.id == "chosen"));
    // Not the chosen one's file.
    fs::write(&system, home.theme(9)).unwrap();
    app.stays();
    home.choose("chosen");
    assert_eq!(app.next_gutter(), 9.0);
    fs::write(&system, home.theme(10)).unwrap();
    assert_eq!(app.next_gutter(), 10.0);
}

/// The themes this build has compiled in; none, unless it replaced
/// `contributed.rs`.
#[test]
fn a_file_replaces_a_compiled_theme_of_its_id() {
    for compiled in denial_look::contributed::THEMES {
        let home = Home::new(compiled.id);
        assert_eq!(Look::load().theme, *compiled);
        fs::create_dir_all(home.folder("data")).unwrap();
        fs::write(home.file(), home.theme(8)).unwrap();
        let mut app = App::open();
        assert_eq!(app.look.theme.space.gutter.touch, 8.0);
        let ids = theme::themes().filter(|theme| theme.id == compiled.id);
        assert_eq!(ids.count(), 1);
        // For the shell only: not a theme here, so the compiled one's again.
        let shell_only = home.theme(8).replace("\"apps\"", "\"shell\"");
        replace(&home.file(), &shell_only);
        assert_eq!(app.next_gutter(), compiled.space.gutter.touch);
        assert_eq!(app.look.theme, *compiled);
    }
}

#[test]
fn each_watch_in_a_process_sees_the_change() {
    let home = Home::new("two");
    fs::create_dir_all(home.folder("data")).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    let (mut first, mut second) = (App::open(), App::open());
    fs::write(home.file(), home.theme(9)).unwrap();
    assert_eq!(first.next_gutter(), 9.0);
    assert_eq!(second.next_gutter(), 9.0);
}

#[test]
fn an_edit_between_loading_and_watching_is_seen() {
    let home = Home::new("gap");
    fs::create_dir_all(home.folder("data")).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    let look = Look::load();
    fs::write(home.file(), home.theme(9)).unwrap();
    let watch = SettingsWatch::new().unwrap();
    let mut app = App { watch, look };
    assert_eq!(app.next_gutter(), 9.0);
    app.stays();
}

/// Written with no name and then given one, whole: a file of one link that
/// is made, and never closed after.
#[test]
fn a_file_linked_in_from_no_name_is_seen() {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let home = Home::new("nameless");
    fs::create_dir_all(home.folder("data")).unwrap();
    let mut app = App::open();
    app.stays();
    let nameless = fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_TMPFILE)
        .open(home.folder("data"));
    let mut nameless = nameless.expect("a file system with O_TMPFILE");
    nameless.write_all(home.theme(8).as_bytes()).unwrap();
    let from = format!("/proc/self/fd/{}", nameless.as_raw_fd());
    let from = std::ffi::CString::new(from).unwrap();
    let to = std::ffi::CString::new(home.file().to_str().unwrap()).unwrap();
    // SAFETY: both are NUL-terminated strings that outlive the call.
    let linked = unsafe {
        let here = libc::AT_FDCWD;
        libc::linkat(
            here,
            from.as_ptr(),
            here,
            to.as_ptr(),
            libc::AT_SYMLINK_FOLLOW,
        )
    };
    assert_eq!(linked, 0);
    // Seen while it is still open: closing it would be an event of its own.
    assert_eq!(app.next_gutter(), 8.0);
}

#[test]
fn a_data_folder_gone_and_made_again_is_followed() {
    let home = Home::new("again");
    let data = home.root.join("data");
    for away in ["deleted", "renamed"] {
        fs::create_dir_all(home.folder("data")).unwrap();
        fs::write(home.file(), home.theme(8)).unwrap();
        let mut app = App::open();
        assert_eq!(app.look.theme.space.gutter.touch, 8.0);
        if away == "renamed" {
            fs::rename(&data, home.root.join("away")).unwrap();
        } else {
            // The folder itself last, once all in it is followed.
            fs::remove_dir_all(data.join("denial")).unwrap();
            assert_eq!(app.next_gutter(), DENIAL.space.gutter.touch);
            app.stays();
            fs::remove_dir(&data).unwrap();
        }
        while app.changes(Duration::from_millis(150)) {
            app.look = Look::load();
        }
        assert_eq!(app.look.theme, &DENIAL, "{away}");
        fs::create_dir_all(home.folder("data")).unwrap();
        fs::write(home.file(), home.theme(9)).unwrap();
        assert_eq!(app.next_gutter(), 9.0, "{away}");
        fs::remove_dir_all(&data).unwrap();
    }
}

/// What is logged, and on which thread.
struct Lines;

static LINES: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());

impl Lines {
    /// Those of the theme `id` since the last time.
    fn take(id: &str) -> Vec<(ThreadId, String)> {
        let _ = log::set_logger(&Lines);
        log::set_max_level(log::LevelFilter::Warn);
        let lines = std::mem::take(&mut *LINES.lock().unwrap());
        lines
            .into_iter()
            .filter(|(_, line)| line.contains(id))
            .collect()
    }
}

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let line = (std::thread::current().id(), record.args().to_string());
        LINES.lock().unwrap().push(line);
    }

    fn flush(&self) {}
}

#[test]
fn a_folder_that_cannot_be_watched_is_said_once() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new("locked");
    let folder = home.folder("data");
    fs::create_dir_all(&folder).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    // Its files open by name; watching it takes the right to list it.
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o311)).unwrap();
    Lines::take("locked");
    let mut app = App::open();
    for _ in 0..3 {
        home.choose("locked");
        assert_eq!(app.next_gutter(), 8.0);
    }
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    let lines = Lines::take("locked");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].1.contains("denial/themes"), "{lines:?}");
}

/// A refusal is logged by the thread that reads the file.
#[test]
fn a_file_is_not_read_on_the_thread_that_waits() {
    let home = Home::new("apart");
    fs::create_dir_all(home.folder("data")).unwrap();
    let mut app = App::open();
    app.stays();
    Lines::take("apart");
    fs::write(home.file(), "{").unwrap();
    app.stays();
    let lines = Lines::take("apart.json");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_ne!(lines[0].0, std::thread::current().id());
}

#[test]
fn a_package_is_followed_as_a_file_is() {
    let home = Home::new("package");
    fs::create_dir_all(home.folder("data")).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    let mut app = App::open();
    app.stays();
    let package = home.folder("data").join("package");
    fs::create_dir(&package).unwrap();
    app.stays();
    let file = package.join("theme.json");
    fs::write(&file, home.theme(9)).unwrap();
    assert_eq!(app.next_gutter(), 9.0);
    replace(&file, &home.theme(10));
    assert_eq!(app.next_gutter(), 10.0);
    // The file beside it is not the theme now.
    fs::write(home.file(), home.theme(11)).unwrap();
    app.stays();
    // One made whole elsewhere and put in its place, as an installer does.
    let made = home.root.join("made");
    fs::create_dir(&made).unwrap();
    fs::write(made.join("theme.json"), home.theme(12)).unwrap();
    fs::remove_dir_all(&package).unwrap();
    assert_eq!(app.next_gutter(), 11.0);
    fs::rename(&made, &package).unwrap();
    assert_eq!(app.next_gutter(), 12.0);
    fs::write(&file, home.theme(13)).unwrap();
    assert_eq!(app.next_gutter(), 13.0);
    // A theme chosen later is followed in its own package.
    let other = home.folder("data").join("other");
    fs::create_dir(&other).unwrap();
    let theme = |gutter| home.theme(gutter).replace("package", "other");
    fs::write(other.join("theme.json"), theme(14)).unwrap();
    home.choose("other");
    assert_eq!(app.next_gutter(), 14.0);
    fs::write(other.join("theme.json"), theme(15)).unwrap();
    assert_eq!(app.next_gutter(), 15.0);
}

#[test]
fn the_list_has_each_theme_s_name_source_and_swatch() {
    let home = Home::new("listed");
    let folder = home.folder("data");
    fs::create_dir_all(folder.join("listed")).unwrap();
    let file = |id: &str, rest: &str| format!(r#"{{"format": 1, "id": "{id}", {rest}}}"#);
    let apps = r##""name": "Quiet", "apps": {"dark": {"canvas": "#101010"}, "light": {},
        "radii": {"base": 10}, "appTextRatio": 2}"##;
    fs::write(folder.join("listed/theme.json"), file("listed", apps)).unwrap();
    let shell = r#""name": "Bar only", "shell": {}"#;
    fs::write(folder.join("bar.json"), file("bar", shell)).unwrap();
    fs::write(folder.join("broken.json"), "{").unwrap();
    let dark = r#""name": "Night", "apps": {"dark": {}}"#;
    fs::write(folder.join("night.json"), file("night", dark)).unwrap();

    let list = themes::list();
    let compiled = denial_look::contributed::THEMES.len();
    assert_eq!(list.len(), 5 + compiled);
    let names: Vec<_> = list.iter().map(|theme| theme.name.as_str()).collect();
    assert_eq!(
        names[..5],
        ["Denial", "Bar only", "broken", "Night", "Quiet"]
    );
    let problems = list.iter().map(|theme| theme.problem.as_deref());
    let problems: Vec<_> = problems.take(5).collect();
    let (broken, night) = ("not valid JSON, line 1", "no light colours");
    assert_eq!(problems, [None, None, Some(broken), Some(night), None]);
    assert!(!list[2].shell_only && !list[4].shell_only);
    assert_eq!(list[0].source, Source::BuiltIn);
    assert_eq!(list[1].source, Source::File(folder.join("bar.json")));
    assert_eq!((list[1].theme, list[1].shell_only), (&DENIAL, true));
    assert_eq!(list[4].source, Source::Package(folder.join("listed")));
    let dark = list[4].swatch(Appearance::Dark);
    assert_eq!((dark.ground, dark.tier1), (0x101010, DENIAL.dark.raised));
    assert!((dark.radius - 18.0).abs() < 1e-3, "{dark:?}");
    let light = list[4].swatch(Appearance::Light);
    assert_eq!(light.tier2, DENIAL.light.control);
    assert!(
        list[5..]
            .iter()
            .all(|theme| theme.source == Source::Compiled)
    );
}

#[test]
fn a_package_s_fonts_come_and_go_with_it() {
    let home = Home::new("fonts");
    let package = home.folder("data").join("fonts");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("theme.json"), home.theme(8)).unwrap();
    let mut app = App::open();
    app.stays();
    assert!(app.look.theme_fonts.is_empty());
    // The folder made later, a file that is no font, then one that is.
    let fonts = package.join("fonts");
    fs::create_dir(&fonts).unwrap();
    fs::write(fonts.join("licence.txt"), "OFL").unwrap();
    app.stays();
    let mut data = b"OTTO\0\x01\0\0\0\0\0\0name\0\0\0\0\0\0\0\x1c\0\0\0\x04".to_vec();
    data.extend([0; 4]);
    fs::write(fonts.join("a.otf"), &data).unwrap();
    app.next_gutter();
    assert_eq!(app.look.theme_fonts.len(), 1);
    assert_eq!(app.look.theme_fonts[0].data(), data);
    fs::remove_file(fonts.join("a.otf")).unwrap();
    app.next_gutter();
    assert!(app.look.theme_fonts.is_empty());
    fs::write(fonts.join("a.otf"), &data).unwrap();
    app.next_gutter();
    home.choose("denial");
    app.next_gutter();
    assert!(app.look.theme_fonts.is_empty());
}

#[test]
fn a_package_s_icons_come_and_go_with_it() {
    let home = Home::new("icons");
    let package = home.folder("data").join("icons");
    let icons = package.join("icons");
    fs::create_dir_all(&package).unwrap();
    // No section for the apps: the icons need none.
    let file = r#"{"format": 1, "id": "icons", "icons": {"stroke": 1.5}}"#;
    fs::write(package.join("theme.json"), file).unwrap();
    let mut app = App::open();
    app.stays();
    assert!(app.look.theme_icons.is_none());

    let shape = |width| format!(r#"<svg viewBox="0 0 24 24"><path d="M1 1h{width}"/></svg>"#);
    let list = include_str!("../theme_icons/meanings.json");
    let list: serde_json::Value = serde_json::from_str(list).unwrap();
    let write = |width| {
        for meaning in list["meanings"].as_array().unwrap() {
            let name = meaning["name"].as_str().unwrap();
            for file in [format!("{name}.svg"), format!("{name}.on.svg")] {
                fs::write(icons.join(file), shape(width)).unwrap();
            }
        }
    };
    fs::create_dir(&icons).unwrap();
    fs::write(icons.join("LICENSE"), "ISC").unwrap();
    app.stays();
    write(2);
    app.next_gutter();
    let first = app.look.theme_icons.clone().unwrap();
    assert!(first.svg("close").unwrap().contains(r#"stroke-width="1.5""#));
    // Written again as they are, and one that no app draws: nothing to say.
    write(2);
    fs::write(icons.join("mine.svg"), shape(4)).unwrap();
    assert!(!app.changes(Duration::from_millis(600)), "a change arrived");
    // One edited in place.
    fs::write(icons.join("close.svg"), shape(3)).unwrap();
    app.next_gutter();
    assert_ne!(app.look.theme_icons.clone().unwrap().key, first.key);
    // A file that is refused keeps them; with too few there are none.
    fs::write(package.join("theme.json"), "{").unwrap();
    assert!(!app.changes(Duration::from_millis(600)), "a change arrived");
    fs::write(package.join("theme.json"), file).unwrap();
    fs::remove_dir_all(&icons).unwrap();
    app.next_gutter();
    assert!(app.look.theme_icons.is_none());
}

#[test]
fn a_suggested_accent_is_used_only_when_the_user_picks_the_theme_s() {
    let home = Home::new("accent");
    fs::create_dir_all(home.folder("data")).unwrap();
    let theme = |accent: &str| {
        let suggests = format!(r##", "suggests": {{"accent": "#{accent}"}}, "apps""##);
        home.theme(8).replace(", \"apps\"", &suggests)
    };
    fs::write(home.file(), theme("112233")).unwrap();
    let settle = |source: &str| {
        let keys = format!(
            r#"{{"theme": "accent", "accentSource": "{source}", "customAccentColor": 4289379276}}"#
        );
        let file = home.root.join("run/denial/settings.json");
        replace(&file, &format!(r#"{{"appearance": {keys}}}"#));
    };
    settle("custom");
    let mut app = App::open();
    assert_eq!(app.look.chosen_accent, 0xAABBCC);
    assert_eq!(app.look.suggested_accent, Some(0x112233));
    settle("theme");
    app.next_gutter();
    assert_eq!(app.look.chosen_accent, 0x112233);
    // Edited, it is seen; taken out, the accent is the user's own.
    fs::write(home.file(), theme("445566")).unwrap();
    app.next_gutter();
    assert_eq!(app.look.chosen_accent, 0x445566);
    fs::write(home.file(), home.theme(8)).unwrap();
    app.next_gutter();
    assert_eq!(app.look.chosen_accent, 0xAABBCC);
    // From a theme for the shell only, too.
    let shell = theme("112233").replace("\"apps\"", "\"shell\"");
    fs::write(home.file(), shell).unwrap();
    app.next_gutter();
    assert_eq!(app.look.chosen_accent, 0x112233);
    assert_eq!(app.look.theme, &DENIAL);
}

#[test]
fn a_theme_s_surfaces_hold_whatever_the_transparency_setting_is() {
    let home = Home::new("surfaces");
    fs::create_dir_all(home.folder("data")).unwrap();
    let alphas = |section: &str, surfaces: &str, mode: &str| {
        let beside = format!(r#""surfaces": {surfaces}, "{section}""#);
        fs::write(home.file(), home.theme(8).replace("\"apps\"", &beside)).unwrap();
        let glass = r#""glass": {"windowOpacity": 0.3, "appPanelOpacity": 0.6}"#;
        let keys = format!(r#""theme": "surfaces", "transparencyMode": "{mode}", {glass}"#);
        let file = home.root.join("run/denial/settings.json");
        replace(&file, &format!(r#"{{"appearance": {{{keys}}}}}"#));
        let look = Look::load();
        let listed = themes::list();
        let listed = listed.iter().find(|theme| theme.id == "surfaces").unwrap();
        assert_eq!(listed.surfaces, look.surfaces);
        assert_eq!(listed.shell_only, section == "shell");
        (look.window_alpha, look.panel_alpha)
    };
    let (solid, glass) = ((1.0, 1.0), (0.3, 0.6));
    // Of a theme for the shell only, too.
    for section in ["apps", "shell"] {
        for mode in ["off", "glass", "blur"] {
            assert_eq!(alphas(section, "\"opaque\"", mode), solid, "{mode}");
            assert_eq!(alphas(section, "\"glass\"", mode), glass, "{mode}");
        }
        assert_eq!(alphas(section, "null", "off"), solid);
        assert_eq!(alphas(section, "null", "glass"), glass);
        assert_ne!(alphas(section, "null", "blur"), glass);
    }
}

#[test]
fn a_change_of_a_theme_s_surfaces_alone_is_seen() {
    let home = Home::new("material");
    fs::create_dir_all(home.folder("data")).unwrap();
    fs::write(home.file(), home.theme(8)).unwrap();
    let mut app = App::open();
    app.stays();
    let opaque = home
        .theme(8)
        .replace("\"apps\"", "\"surfaces\": \"opaque\", \"apps\"");
    fs::write(home.file(), opaque).unwrap();
    assert_eq!(app.next_gutter(), 8.0);
    assert_eq!(app.look.window_alpha, 1.0);
}
