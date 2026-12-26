//! A change of look reaches every text field, an open dialog's too.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use denial_look::{Input, Look};
use denial_look_gpui::input::TextInput;
use gpui::{
    App, AppContext, Entity, Focusable, TestAppContext, TestBackgroundExecutorExt,
};
use serde_json::json;

use crate::settings::{Dialog, Settings, test_window};

/// The tests below, where no theme of the machine's reaches them.
#[test]
fn a_change_of_look_reaches_the_fields() {
    if denial_look::alone().is_none() {
        // Each in a home of its own: one chooses a theme there.
        for test in ["alone_a_theme_s_change", "alone_the_fields"] {
            let test = format!("settings::fields::tests::{test}");
            denial_look::run_alone(&test, 1, &[Input::Touch]);
        }
    }
}

/// A PIN half typed stays, and can be typed on, when Denial's settings name
/// another theme: read from the file, and taken at the end of a fade.
#[gpui::test]
fn alone_a_theme_s_change_keeps_what_is_typed(cx: &mut TestAppContext) {
    let Some(home) = denial_look::alone() else {
        return;
    };
    let theme = json!({"format": 1, "id": "ink", "name": "Ink", "apps": {}});
    std::fs::write(home.join("data/denial/themes/ink.json"), theme.to_string()).unwrap();
    let (view, mut cx) = test_window::open(cx);
    view.update_in(&mut cx, |this, window, cx| {
        this.show(Dialog::ChangePin { error: None }, cx);
        window.focus(&this.current_pin.focus_handle(cx), cx);
    });
    test_window::frame(&cx);
    cx.simulate_input("2468");
    let typed = |this: &Settings, cx: &App| this.current_pin.read(cx).text().to_owned();
    assert_eq!(view.read_with(&cx, typed), "2468");

    let settings = json!({"appearance": {"theme": "ink"}});
    std::fs::write(home.join("new.json"), settings.to_string()).unwrap();
    std::fs::rename(home.join("new.json"), home.join("config/denial/settings.json")).unwrap();
    // The file is followed on the real clock, the fade on the test's.
    let started = Instant::now();
    let mut faded = false;
    while view.read_with(&cx, |this, _| this.look.theme.id != "ink") {
        assert!(started.elapsed() < Duration::from_secs(20), "the theme never came");
        std::thread::sleep(Duration::from_millis(5));
        cx.run_until_parked();
        faded |= view.read_with(&cx, |this, _| this.theme_changing(Instant::now()));
        assert_eq!(view.read_with(&cx, typed), "2468");
        cx.executor().advance_clock(Duration::from_millis(16));
    }
    assert!(faded, "the old look fades out first");
    test_window::frame(&cx);
    cx.simulate_input("1");
    assert_eq!(view.read_with(&cx, typed), "24681");
    view.read_with(&cx, |this, _| assert!(this.dialog.is_open()));
}

/// A field is told of its colours by `restyle`, which notifies it.
#[gpui::test]
fn alone_the_fields_of_an_open_pin_dialog_are_told(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    let (view, mut cx) = test_window::open(cx);
    let look = |scheme: &str| {
        let settings = json!({"appearance": {"colorSchemePreference": scheme}});
        Look::from_settings(&settings)
    };
    let told = Rc::<RefCell<BTreeSet<&'static str>>>::default();
    let later = view.update(&mut cx, |this, cx| {
        this.show(Dialog::ChangePin { error: None }, cx);
        // One nobody thought of when the change of look was written.
        cx.new(|cx| TextInput::new("Later", &this.look, 1, cx))
    });
    cx.run_until_parked();
    let watched: [(&'static str, Entity<TextInput>); 5] = view.read_with(&cx, |this, _| {
        [
            ("current", this.current_pin.clone()),
            ("new", this.new_pin.clone()),
            ("again", this.pin_again.clone()),
            ("search", this.search.clone()),
            ("later", later.clone()),
        ]
    });
    let _watch = watched.each_ref().map(|(name, field)| {
        let (name, told) = (*name, told.clone());
        cx.update(|_, cx| {
            cx.observe(field, move |_, _| {
                told.borrow_mut().insert(name);
            })
        })
    });
    for scheme in ["preferLight", "preferDark"] {
        told.borrow_mut().clear();
        view.update(&mut cx, |this, cx| this.receive_look(look(scheme), cx));
        cx.run_until_parked();
        let all = BTreeSet::from(["current", "new", "again", "search", "later"]);
        assert_eq!(*told.borrow(), all, "on {scheme}");
        view.read_with(&cx, |this, _| assert!(this.dialog.is_open()));
    }
}
