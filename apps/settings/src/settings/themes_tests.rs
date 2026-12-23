//! The Theme page on real theme files and over a stand-in for deniald's
//! settings document, so what is checked is what Settings writes and draws.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gpui::{Entity, Modifiers, TestAppContext, TestBackgroundExecutorExt, VisualTestContext, size};

use super::*;
use crate::settings::{dialog_tests::no_buses, test_window};

/// The settings document as deniald keeps it.
#[derive(Default)]
struct Kept {
    document: Value,
    revision: u64,
    /// Another change gets there first, this many times.
    conflicts: usize,
    /// Every revision an apply named, and what it asked to keep.
    applied: Vec<(u64, Value)>,
    followers: Vec<UnixStream>,
}

impl Kept {
    fn snapshot(&self) -> Value {
        json!({"revision": self.revision, "document": self.document.to_string()})
    }

    fn keep(&mut self, document: Value) {
        self.document = document;
        self.revision += 1;
        let snapshot = self.snapshot();
        self.followers
            .retain_mut(|to| say(to, &json!({"ok": true, "result": snapshot})));
    }
}

fn say(to: &mut UnixStream, answer: &Value) -> bool {
    writeln!(to, "{answer}").is_ok()
}

fn lock(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Answers the three calls Settings makes about its document, as
/// docs/protocol/control-v1.md has them.
fn serve(socket: &Path, document: Value) -> Arc<Mutex<Kept>> {
    let kept = Arc::new(Mutex::new(Kept {
        document,
        revision: 7,
        ..Kept::default()
    }));
    let listener = UnixListener::bind(socket).expect("the socket");
    let served = kept.clone();
    std::thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            let mut line = String::new();
            let mut from = BufReader::new(connection.try_clone().expect("a second handle"));
            if from.read_line(&mut line).unwrap_or(0) == 0 {
                continue;
            }
            answer(
                &served,
                connection,
                &serde_json::from_str(&line).expect("JSON"),
            );
        }
    });
    kept
}

fn answer(kept: &Mutex<Kept>, mut to: UnixStream, asked: &Value) {
    let mut kept = lock(kept);
    match asked["method"].as_str() {
        Some("settings.document.get") => {
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
        }
        Some("settings.document.subscribe") => {
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
            kept.followers.push(to);
        }
        Some("settings.document.apply") => {
            if kept.conflicts > 0 {
                kept.conflicts -= 1;
                kept.revision += 1;
            }
            let expected = asked["params"]["expected_revision"].as_u64().unwrap();
            let document = asked["params"]["document"].as_str().unwrap();
            let document: Value = serde_json::from_str(document).unwrap();
            kept.applied.push((expected, document.clone()));
            if expected != kept.revision {
                say(
                    &mut to,
                    &json!({"ok": false, "error": {"code": "conflict"}}),
                );
                return;
            }
            kept.keep(document);
            say(&mut to, &json!({"ok": true, "result": kept.snapshot()}));
        }
        _ => {
            say(
                &mut to,
                &json!({"ok": false, "error": {"code": "unknown_method"}}),
            );
        }
    }
}

/// One test's Settings on the Theme page of a desk window, its deniald, and
/// the one theme folder there is. One at a time: the folder is named by the
/// environment, which every test here shares.
struct Page {
    view: Entity<Settings>,
    cx: VisualTestContext,
    kept: Arc<Mutex<Kept>>,
    root: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn theme(name: &str) -> String {
    json!({"format": 1, "id": name, "name": titled(name), "apps": {}}).to_string()
}

fn titled(id: &str) -> String {
    id[..1].to_uppercase() + &id[1..]
}

fn page(themes: &[&str], appearance: Value, cx: &mut TestAppContext) -> Page {
    static ALONE: Mutex<()> = Mutex::new(());
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    no_buses();
    let root = std::env::temp_dir().join(format!("settings-themes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("denial/themes")).unwrap();
    // SAFETY: only these tests read or set these, one at a time, and through
    // std::env, whose lock orders them with other readers.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", &root);
        std::env::set_var("XDG_DATA_DIRS", root.join("none"));
    }
    let kept = serve(
        &root.join("control.sock"),
        json!({"appearance": appearance, "power": {"idleDpmsEnabled": true}}),
    );
    let (view, mut cx) = test_window::open(cx);
    cx.simulate_resize(size(px(1000.), px(720.)));
    let link = denial::Link::at(root.join("control.sock"));
    view.update(&mut cx, |this, cx| {
        this.denial.link = link;
        this.denial.document = None;
        this._display = cx.spawn(async move |this, cx| Settings::follow_display(this, cx).await);
    });
    let mut page = Page {
        view,
        cx,
        kept,
        root,
        _alone: alone,
    };
    for id in themes {
        page.put(id, &theme(id));
    }
    page.view.update_in(&mut page.cx, |this, window, cx| {
        this.open(Screen::Themes, window, cx)
    });
    page.until("the page", |this| {
        this.denial.document.is_some() && !this.themes.rows.is_empty()
    });
    page.settle();
    page
}

impl Page {
    fn file(&self, id: &str) -> PathBuf {
        self.root.join(format!("denial/themes/{id}.json"))
    }

    fn put(&self, id: &str, content: &str) {
        std::fs::write(self.file(id), content).unwrap();
    }

    /// Runs Settings until `done`: its deniald answers from another thread.
    fn until(&mut self, what: &str, done: impl Fn(&Settings) -> bool) {
        for _ in 0..400 {
            test_window::frame(&self.cx);
            if self.view.read_with(&self.cx, |this, _| done(this)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("waited in vain for {what}");
    }

    /// Past what moves as a page opens.
    fn settle(&mut self) {
        std::thread::sleep(Duration::from_millis(700));
        self.view.update(&mut self.cx, |_, cx| cx.notify());
        test_window::frame(&self.cx);
    }

    /// Lets the folders be read again.
    fn read_again(&mut self) {
        self.cx.executor().advance_clock(READ * 2);
        test_window::frame(&self.cx);
    }

    /// The rows: each id, and whether it can be picked.
    fn rows(&self) -> Vec<(String, bool)> {
        self.view.read_with(&self.cx, |this, _| {
            let rows = this.themes.rows.iter();
            rows.map(|row| (row.id.clone(), row.usable)).collect()
        })
    }

    fn in_use(&self) -> String {
        self.view
            .read_with(&self.cx, |this, _| this.theme_in_use().unwrap().to_owned())
    }

    fn click(&mut self, selector: &'static str) {
        let row = self.cx.debug_bounds(selector).expect("the row is drawn");
        self.cx.simulate_click(row.center(), Modifiers::none());
        test_window::frame(&self.cx);
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        test_window::frame(&self.cx);
    }

    /// Enter or Space, down and up: a pick comes with the key's release.
    fn press(&mut self, key: &'static str) {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
        test_window::frame(&self.cx);
    }

    fn on(&self) -> Option<String> {
        self.view
            .read_with(&self.cx, |this, _| this.themes.on.clone())
    }

    fn applied(&self) -> Vec<(u64, Value)> {
        lock(&self.kept).applied.clone()
    }

    fn until_applied(&mut self, count: usize) {
        let kept = self.kept.clone();
        self.until("the write", |_| lock(&kept).applied.len() >= count);
        test_window::frame(&self.cx);
    }
}

fn usable(ids: &[&str]) -> Vec<(String, bool)> {
    ids.iter().map(|id| (id.to_string(), true)).collect()
}

#[gpui::test]
fn the_list_is_denial_s_own_then_the_installed_by_name(cx: &mut TestAppContext) {
    let page = page(&["ink", "ash"], json!({"theme": "ink"}), cx);
    assert_eq!(page.rows(), usable(&["denial", "ash", "ink"]));
    assert_eq!(page.in_use(), "ink");
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.theme_name(), "Ink");
        let details: Vec<_> = this
            .themes
            .rows
            .iter()
            .map(|row| row.detail.clone())
            .collect();
        let said = [
            "Built in, the default",
            "From the file ash.json",
            "From the file ink.json",
        ];
        assert_eq!(details, said);
    });
}

#[gpui::test]
fn no_theme_key_means_denial_s_own(cx: &mut TestAppContext) {
    let page = page(&["ink"], json!({}), cx);
    assert_eq!(page.in_use(), "denial");
}

#[gpui::test]
fn a_tap_writes_the_theme_and_no_other_key(cx: &mut TestAppContext) {
    let kept = json!({
        "accentSource": "wallpaper", "colorSchemePreference": "preferLight",
        "customAccentColor": 4288269976_u32, "interfaceCornerRadiusScale": 1.2, "fontFamily": "Inter",
    });
    let mut page = page(&["ink"], kept.clone(), cx);
    page.click("theme-ink");
    // The check moves with the tap, before Denial answers.
    assert_eq!(page.in_use(), "ink");
    page.until_applied(1);
    let mut expected = kept;
    expected["theme"] = json!("ink");
    let expected = json!({"appearance": expected, "power": {"idleDpmsEnabled": true}});
    assert_eq!(page.applied(), [(7, expected)]);
}

#[gpui::test]
fn a_change_that_got_there_first_is_kept(cx: &mut TestAppContext) {
    let mut page = page(&["ink"], json!({}), cx);
    lock(&page.kept).conflicts = 1;
    page.click("theme-ink");
    page.until_applied(2);
    let revisions: Vec<u64> = page
        .applied()
        .iter()
        .map(|(revision, _)| *revision)
        .collect();
    assert_eq!(revisions, [7, 8]);
    assert_eq!(lock(&page.kept).document["appearance"]["theme"], "ink");
}

#[gpui::test]
fn the_theme_in_use_is_not_written_again(cx: &mut TestAppContext) {
    let mut page = page(&["ink"], json!({"theme": "ink"}), cx);
    page.click("theme-ink");
    std::thread::sleep(Duration::from_millis(100));
    test_window::frame(&page.cx);
    assert!(page.applied().is_empty());
}

#[gpui::test]
fn a_theme_put_there_while_the_page_is_open_appears(cx: &mut TestAppContext) {
    let mut page = page(&[], json!({}), cx);
    assert_eq!(page.rows(), usable(&["denial"]));
    let note = |page: &Page| page.view.read_with(&page.cx, |this, _| this.themes_note());
    let folder = page.root.join("denial/themes");
    assert_eq!(
        note(&page),
        format!(
            "To add a theme, put its file or folder in {}.",
            folder.display()
        )
    );
    page.put("ink", &theme("ink"));
    page.read_again();
    assert_eq!(page.rows(), usable(&["denial", "ink"]));
    assert!(note(&page).starts_with("Your accent, dark or light"));
    page.click("theme-ink");
    page.until_applied(1);
}

#[gpui::test]
fn a_deleted_theme_goes_and_the_one_in_use_keeps_its_row(cx: &mut TestAppContext) {
    let mut page = page(&["ash", "ink", "zinc"], json!({"theme": "ink"}), cx);
    std::fs::remove_file(page.file("ash")).unwrap();
    std::fs::remove_file(page.file("ink")).unwrap();
    page.read_again();
    let rows = [("denial", true), ("ink", false), ("zinc", true)];
    assert_eq!(
        page.rows(),
        rows.map(|(id, usable)| (id.to_owned(), usable))
    );
    // Still by the name it had, still the one Denial keeps.
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.theme_name(), "Ink");
        assert_eq!(
            this.themes.rows[1].detail,
            "Not installed. Denial's look is used instead"
        );
    });
    assert_eq!(page.in_use(), "ink");
    page.click("theme-ink");
    assert!(page.applied().is_empty());
    page.click("theme-denial");
    page.until_applied(1);
    // Nobody uses it now, so its row goes too.
    assert_eq!(page.rows(), usable(&["denial", "zinc"]));
}

#[gpui::test]
fn a_refused_theme_says_why_and_is_not_picked(cx: &mut TestAppContext) {
    let mut page = page(&["ink"], json!({}), cx);
    let dark = json!({"format": 1, "id": "ash", "name": "Ash", "apps": {"dark": {}}});
    page.put("ash", &dark.to_string());
    page.read_again();
    assert_eq!(page.rows()[1], ("ash".to_owned(), false));
    page.view.read_with(&page.cx, |this, _| {
        let ash = &this.themes.rows[1];
        assert_eq!(ash.detail, "Cannot be used: no light colours");
        assert!(ash.swatches.is_none());
    });
    page.click("theme-ash");
    page.keys("tab down");
    assert_eq!(
        page.on().as_deref(),
        Some("ink"),
        "the keyboard passes it by"
    );
    assert!(page.applied().is_empty());
}

#[gpui::test]
fn the_keyboard_moves_picks_and_goes_back(cx: &mut TestAppContext) {
    let mut page = page(&["ash", "ink"], json!({}), cx);
    page.keys("tab");
    assert_eq!(page.on().as_deref(), Some("denial"));
    page.keys("down down");
    assert_eq!(page.on().as_deref(), Some("ink"));
    page.keys("up");
    assert_eq!(page.on().as_deref(), Some("ash"));
    page.keys("shift-tab tab tab");
    assert_eq!(page.on().as_deref(), Some("ink"));
    assert!(page.applied().is_empty(), "moving picks nothing");
    page.press("enter");
    page.until_applied(1);
    assert_eq!(page.in_use(), "ink");
    page.keys("up");
    page.press("space");
    page.until_applied(2);
    assert_eq!(page.in_use(), "ash");
    // A pointer takes the line away.
    page.click("theme-ash");
    assert_eq!(page.on(), None);
}

#[gpui::test]
fn the_keyboard_opens_the_page_from_wallpaper_and_style(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new("escape", crate::settings::Back, None)]);
    });
    let mut page = page(&["ink"], json!({}), cx);
    page.keys("escape");
    page.settle();
    assert!(
        page.view
            .read_with(&page.cx, |this, _| this.screen.is_page("style"))
    );
    page.keys("tab");
    assert_eq!(page.on().as_deref(), Some(DOOR));
    page.press("enter");
    assert!(
        page.view
            .read_with(&page.cx, |this, _| this.screen == Screen::Themes)
    );
}

#[gpui::test]
fn a_row_that_goes_under_the_keyboard_leaves_the_keys_working(cx: &mut TestAppContext) {
    let mut page = page(&["ink"], json!({}), cx);
    page.keys("tab down");
    assert_eq!(page.on().as_deref(), Some("ink"));
    std::fs::remove_file(page.file("ink")).unwrap();
    page.read_again();
    assert_eq!(page.on(), None);
    page.keys("tab");
    assert_eq!(page.on().as_deref(), Some("denial"));
}

#[gpui::test]
fn the_keyboard_brings_its_row_into_view(cx: &mut TestAppContext) {
    let ids: Vec<String> = (10..50).map(|ix| format!("t{ix}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut page = page(&ids, json!({}), cx);
    page.keys("shift-tab");
    let last = page.on().expect("a row");
    let height = px(720.);
    for (id, key) in [(last, ""), ("denial".to_owned(), "tab")] {
        if !key.is_empty() {
            page.keys(key);
        }
        page.view.update(&mut page.cx, |_, cx| cx.notify());
        test_window::frame(&page.cx);
        let row = page
            .view
            .read_with(&page.cx, |this, _| this.themes.drawn.borrow()[&id]);
        assert_eq!(page.on().as_deref(), Some(id.as_str()));
        assert!(
            row.top() >= px(0.) && row.bottom() <= height,
            "{id} at {row:?}"
        );
    }
}

#[gpui::test]
fn the_page_and_its_scroll_stay_as_the_theme_changes(cx: &mut TestAppContext) {
    let ids: Vec<String> = (10..50).map(|ix| format!("t{ix}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut page = page(&ids, json!({}), cx);
    let scrolled = |page: &Page| {
        page.view
            .read_with(&page.cx, |this, _| this.scrolled(&Screen::Themes).unwrap())
    };
    page.view.update(&mut page.cx, |this, cx| {
        let offset = gpui::point(px(0.), px(-300.));
        this.scroll(&Screen::Themes).set_offset(offset);
        cx.notify();
    });
    test_window::frame(&page.cx);
    let look = Look::from_settings(&json!({"appearance": {"theme": "t20"}}));
    assert_eq!(look.theme.id, "t20");
    page.view
        .update(&mut page.cx, |this, cx| this.receive_look(look, cx));
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.look.theme.id, "denial", "the old look leaves first");
        assert!(this.theme_fade(Instant::now()).is_some());
    });
    page.cx.executor().advance_clock(Duration::from_millis(400));
    page.settle();
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.look.theme.id, "t20");
        assert!(this.theme_fade(Instant::now()).is_none());
        assert!(this.screen == Screen::Themes);
    });
    assert_eq!(scrolled(&page), 300.0);
}

#[gpui::test]
fn with_motion_off_a_theme_changes_at_once(cx: &mut TestAppContext) {
    let page = page(&["ink"], json!({}), cx);
    let settings = json!({"appearance": {"theme": "ink"}, "animations": {"durationScale": 0}});
    let mut cx = page.cx.clone();
    page.view.update(&mut cx, |this, cx| {
        this.receive_look(Look::from_settings(&settings), cx);
        assert_eq!(this.look.theme.id, "ink");
        assert!(this.theme_fade(Instant::now()).is_none());
    });
}

#[gpui::test]
fn picking_the_theme_s_accent_writes_only_its_source(cx: &mut TestAppContext) {
    let kept =
        json!({"theme": "ink", "accentSource": "custom", "customAccentColor": 4288269976_u32});
    let mut page = page(&["ink"], kept.clone(), cx);
    let item = crate::catalog::find("style.accent").unwrap();
    page.view.update(&mut page.cx, |this, cx| {
        this.look.suggested_accent = Some(0x9F_D3C7);
        this.choose(item, cx);
        let Some(super::super::Dialog::PickColour { options, .. }) = this.dialog.shown() else {
            panic!("the accent's menu is up");
        };
        assert_eq!(options[0].0, "From wallpaper");
        assert_eq!(options[1], ("Ink's accent".into(), 0x9F_D3C7));
    });
    page.view
        .update_in(&mut page.cx, |this, window, cx| this.pick(1, window, cx));
    page.until_applied(1);
    let mut expected = kept;
    expected["accentSource"] = json!("theme");
    assert_eq!(page.applied()[0].1["appearance"], expected);
    page.view.update(&mut page.cx, |this, cx| {
        assert_eq!(this.accent_name(), "Ink's accent");
        // A theme that suggests none: the user's own colour, by its value.
        this.look.suggested_accent = None;
        assert_eq!(this.accent_name(), "#99CE98");
        this.choose(item, cx);
        let Some(super::super::Dialog::PickColour {
            options, picked, ..
        }) = this.dialog.shown()
        else {
            panic!("the accent's menu is up");
        };
        assert!(options.iter().all(|(name, _)| !name.contains("accent")));
        assert_eq!(options[*picked].0, "Custom");
    });
}

#[test]
fn the_home_folder_is_written_short() {
    let path = Path::new("/home/a/.local/share/denial/themes");
    assert_eq!(
        shown_path(path, Some(Path::new("/home/a"))),
        "~/.local/share/denial/themes"
    );
    assert_eq!(
        shown_path(path, Some(Path::new("/home/ab"))),
        path.display().to_string()
    );
    assert_eq!(
        shown_path(Path::new("/data/themes"), Some(Path::new("/home/a"))),
        "/data/themes"
    );
}
