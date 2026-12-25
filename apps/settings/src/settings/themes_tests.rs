//! The Theme page: the list, the write, the keyboard and the change of look.

use std::path::Path;

use gpui::{TestAppContext, TestBackgroundExecutorExt};

use super::*;
use crate::settings::page_tests::{Page, lock, page, theme};
use crate::settings::test_window;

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
    let note = |page: &Page| {
        page.view
            .read_with(&page.cx, |this, _| this.themes_note_words())
    };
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
        assert_eq!(this.shown(item), "Ink's accent");
        // A theme that suggests none: the user's own colour.
        this.look.suggested_accent = None;
        assert_eq!(this.shown(item), "Custom");
        this.choose(item, cx);
        let Some(super::super::Dialog::PickColour {
            options, picked, ..
        }) = this.dialog.shown()
        else {
            panic!("the accent's menu is up");
        };
        assert!(options.iter().all(|(name, _)| !name.contains("accent")));
        assert_eq!(*picked, options.len(), "none of them is in use");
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

#[test]
fn a_swatch_leaves_only_for_a_word_that_then_fits() {
    let gives = |words: &[f32]| gives_way(words, 160.0, 210.0);
    assert!(!gives(&[80.0, 160.0]));
    assert!(gives(&[80.0, 168.0]));
    assert!(gives(&[210.0]));
    // Longer than the row: it breaks either way.
    assert!(!gives(&[80.0, 211.0]));
    assert!(gives(&[168.0, 900.0]));
}

#[test]
fn a_line_breaks_between_words_hyphens_and_slashes() {
    let words = |text| super::words(text).collect::<Vec<_>>();
    assert_eq!(
        words("From the file design-language.json"),
        ["From", "the", "file", "design", "language.json"]
    );
    assert!(words("来自文件").is_empty());
}

#[gpui::test]
fn motion_turned_off_ends_a_fade_that_waits(cx: &mut TestAppContext) {
    let page = page(&["ink", "ash"], json!({}), cx);
    let look = |theme: &str, scale: u32| {
        let settings =
            json!({"appearance": {"theme": theme}, "animations": {"durationScale": scale}});
        Look::from_settings(&settings)
    };
    let mut cx = page.cx.clone();
    page.view.update(&mut cx, |this, cx| {
        this.receive_look(look("ink", 1), cx);
        assert_eq!(this.look.theme.id, "denial", "the old look leaves first");
        this.receive_look(look("ash", 0), cx);
        assert_eq!(this.look.theme.id, "ash");
        assert!(!this.theme_changing(Instant::now()));
        assert!(this.theme_fade(Instant::now()).is_none());
    });
    // Nothing the fade had started comes later.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    page.view
        .read_with(&cx, |this, _| assert_eq!(this.look.theme.id, "ash"));
}

#[gpui::test]
fn an_id_too_long_to_keep_is_refused_and_never_written(cx: &mut TestAppContext) {
    let (longest, longer) = ("a".repeat(64), "b".repeat(65));
    let mut page = page(&[&longest, &longer], json!({}), cx);
    let rows = page.rows();
    assert_eq!(rows[1], (longest.clone(), true));
    assert_eq!(rows[2], (longer.clone(), false));
    page.view.read_with(&page.cx, |this, _| {
        let row = &this.themes.rows[2];
        assert_eq!(
            row.detail,
            "Cannot be used: its id is longer than 64 characters"
        );
        assert!(row.swatches.is_none());
    });
    page.click(format!("theme-{longer}").leak());
    page.view
        .update(&mut page.cx, |this, cx| this.pick_theme(&longer, cx));
    std::thread::sleep(Duration::from_millis(100));
    test_window::frame(&page.cx);
    assert!(page.applied().is_empty());
    page.click(format!("theme-{longest}").leak());
    page.until_applied(1);
    assert_eq!(page.applied()[0].1["appearance"]["theme"], longest);
}

/// Whether a file in the theme folder is read, by anyone.
struct Opened(std::os::fd::OwnedFd);

impl Opened {
    fn watch(page: &Page) -> Self {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let folder = page.root.join("denial/themes");
        let folder = std::ffi::CString::new(folder.to_str().unwrap()).unwrap();
        // SAFETY: inotify_init1 takes flags only and returns a new
        // descriptor, which nothing else owns.
        let fd = unsafe { OwnedFd::from_raw_fd(libc::inotify_init1(libc::IN_NONBLOCK)) };
        // SAFETY: folder is a NUL-terminated string that outlives the call.
        let watch =
            unsafe { libc::inotify_add_watch(fd.as_raw_fd(), folder.as_ptr(), libc::IN_ACCESS) };
        assert!(watch >= 0);
        Self(fd)
    }

    fn any(&self) -> bool {
        use std::os::fd::AsRawFd;
        let mut buffer = [0u8; 4096];
        // SAFETY: read writes at most buffer.len() bytes into buffer.
        let read =
            unsafe { libc::read(self.0.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
        let mut events = &buffer[..usize::try_from(read).unwrap_or(0)];
        let mut files = 0;
        while events.len() >= 16 {
            let number = |at: usize| u32::from_ne_bytes(events[at..at + 4].try_into().unwrap());
            // Listing the folder is an event too, of the folder.
            files += usize::from(number(4) & libc::IN_ISDIR == 0);
            events = &events[16 + number(12) as usize..];
        }
        files > 0
    }
}

#[gpui::test]
fn an_idle_page_opens_no_theme_file(cx: &mut TestAppContext) {
    let mut page = page(&["ash", "ink"], json!({}), cx);
    // Past the time a file that just changed is read once more.
    std::thread::sleep(Duration::from_millis(3100));
    page.read_again();
    let opened = Opened::watch(&page);
    for _ in 0..3 {
        page.read_again();
    }
    assert!(!opened.any(), "nothing changed, and a file was read");
    page.put("ink", &theme("ink").replace("Ink", "Tar"));
    page.read_again();
    assert!(opened.any());
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.themes.rows[2].name, "Tar")
    });
}

#[gpui::test]
fn a_window_nobody_sees_looks_for_no_themes(cx: &mut TestAppContext) {
    let mut page = page(&["ink"], json!({}), cx);
    page.cx
        .simulate_visibility_change(gpui::WindowVisibility::Hidden);
    page.put("ash", &theme("ash"));
    for _ in 0..3 {
        page.read_again();
    }
    let asleep = page
        .view
        .read_with(&page.cx, |this, _| this.themes.rows.len());
    assert_eq!(asleep, 2);
    page.cx
        .simulate_visibility_change(gpui::WindowVisibility::Visible);
    page.until("the new theme", |this| this.themes.rows.len() == 3);
}

#[gpui::test]
fn welcome_looks_for_themes_only_where_it_names_one(cx: &mut TestAppContext) {
    let page = page(&["ink"], json!({}), cx);
    let mut cx = page.cx.clone();
    page.view.update(&mut cx, |this, cx| {
        this.welcome = Some(super::super::welcome::Welcome::new(&this.look));
        for (step, follows) in [(0, false), (3, true), (4, false)] {
            this.welcome_to(step, cx);
            this.follow_themes(cx);
            assert_eq!(this.themes.reading.is_some(), follows, "at step {step}");
        }
    });
}

/// What the accent's menu calls the theme's own colour, and what the two rows
/// of Wallpaper and style that name a theme show.
fn names_shown(page: &mut Page) -> (String, String, String) {
    let theme = page.view.read_with(&page.cx, |this, _| this.look.theme.id);
    page.view.update(&mut page.cx, |this, cx| {
        this.look.suggested_accent = Some(0x9F_D3C7);
        let accent = crate::catalog::find("style.accent").unwrap();
        this.choose(accent, cx);
        let Some(super::super::Dialog::PickColour { options, .. }) = this.dialog.shown() else {
            panic!("the accent's menu is up over {theme}");
        };
        let menu = options[1].0.to_string();
        this.close_dialog();
        let row = this.shown(crate::catalog::find(DOOR).unwrap()).to_string();
        (menu, this.shown(accent).to_string(), row)
    })
}

fn named(name: &str) -> (String, String, String) {
    let accent = format!("{name}'s accent");
    (accent.clone(), accent, name.to_owned())
}

#[gpui::test]
fn a_theme_with_no_name_goes_by_its_id(cx: &mut TestAppContext) {
    let kept = json!({"theme": "ink", "accentSource": "theme"});
    let mut page = page(&[], kept, cx);
    let file = json!({"format": 1, "id": "ink", "apps": {}});
    for (name, shown) in [
        (None, "ink"),
        (Some(""), "ink"),
        (Some(" "), "ink"),
        (Some("Tar"), "Tar"),
    ] {
        let mut file = file.clone();
        if let Some(name) = name {
            file["name"] = json!(name);
        }
        page.put("ink", &file.to_string());
        page.read_again();
        assert_eq!(names_shown(&mut page), named(shown), "with {name:?}");
        page.view.read_with(&page.cx, |this, _| {
            assert_eq!(this.themes.rows[1].name, shown)
        });
    }
}

#[gpui::test]
fn a_theme_has_a_name_before_the_list_is_read(cx: &mut TestAppContext) {
    let mut page = page(
        &["ink"],
        json!({"theme": "ink", "accentSource": "theme"}),
        cx,
    );
    assert_eq!(names_shown(&mut page), named("Ink"));
    page.view.update(&mut page.cx, |this, _| {
        this.themes = Themes::default();
    });
    assert_eq!(names_shown(&mut page), named("ink"));
}

#[gpui::test]
fn a_theme_has_a_name_while_denial_does_not_answer(cx: &mut TestAppContext) {
    let mut page = page(
        &["ink"],
        json!({"theme": "ink", "accentSource": "theme"}),
        cx,
    );
    let look = Look::from_settings(&json!({"appearance": {"theme": "ink"}}));
    page.view.update(&mut page.cx, |this, _| {
        this.look = look;
        this.denial.document = None;
    });
    let (menu, _, row) = names_shown(&mut page);
    assert_eq!((menu.as_str(), row.as_str()), ("Ink's accent", "Ink"));
}

#[gpui::test]
fn the_names_are_read_before_a_page_asks_for_them(cx: &mut TestAppContext) {
    let page = page(&["ink"], json!({"theme": "ink"}), cx);
    let mut cx = page.cx.clone();
    page.view.update_in(&mut cx, |this, window, cx| {
        this.themes = Themes::default();
        this.open(Screen::Home, window, cx);
    });
    for _ in 0..200 {
        test_window::frame(&cx);
        if page
            .view
            .read_with(&cx, |this, _| this.theme_name() == "Ink")
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no name on the home screen");
}
