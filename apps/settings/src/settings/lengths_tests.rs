//! A theme's lengths at nothing and at their most: a dialog's fields and
//! answers stay large enough to hit, apart from each other and in the window,
//! on the smallest phone too.

use std::rc::Rc;

use denial_look::Input;
use denial_look::theme::{DENIAL, Theme};
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

use super::dialog_tests::no_buses;
use super::{Dialog, Settings};

/// The windows they are laid out in: a small phone, and the desktop's.
const WINDOWS: [(f32, f32); 2] = [(360.0, 640.0), (1000.0, 720.0)];

fn themes() -> Vec<(String, &'static Theme)> {
    denial_look::themes_of_every_length()
}

/// One length out of hand is tried on the small phone alone.
fn windows(length: &str) -> &'static [(f32, f32)] {
    match length.contains('.') {
        true => &WINDOWS[..1],
        false => &WINDOWS,
    }
}

/// Every dialog that asks for a PIN or a password, or whether to go on.
fn dialogs() -> Vec<(&'static str, Dialog, usize)> {
    let error = Some("Wrong PIN");
    let confirm = Dialog::Confirm {
        title: "Forget the network?".into(),
        consequence: "Its password goes.".into(),
        action: "Forget",
        confirm: Rc::new(|_, _, _| {}),
    };
    vec![
        ("a SIM's PIN", Dialog::Pin { error }, 1),
        (
            "a first PIN",
            Dialog::LockPin {
                error,
                fingers: true,
            },
            3,
        ),
        ("a new PIN", Dialog::ChangePin { error }, 3),
        ("the PIN", Dialog::CheckPin { error }, 1),
        ("no PIN", Dialog::ClearPin { error }, 1),
        ("a question", confirm, 0),
    ]
}

/// The least a finger or a pointer hits in Settings.
fn least(input: Input) -> f32 {
    match input {
        Input::Touch => 48.0,
        Input::Pointer => 24.0,
    }
}

fn fits(what: &str, drawn: &[(String, Bounds<Pixels>)], window: (f32, f32), least: f32) {
    for (name, bounds) in drawn {
        let at = format!("{what} in {window:?}: {name} is {bounds:?}");
        assert!(bounds.size.height >= px(least - 0.01), "{at}, too low");
        assert!(bounds.size.width >= px(least - 0.01), "{at}, too narrow");
        assert!(
            bounds.left() >= px(0.)
                && bounds.top() >= px(0.)
                && bounds.right() <= px(window.0 + 0.01)
                && bounds.bottom() <= px(window.1 + 0.01),
            "{at}, out of the window"
        );
    }
    for (ix, (name, bounds)) in drawn.iter().enumerate() {
        for (other, beside) in &drawn[ix + 1..] {
            let apart = !bounds.intersects(beside);
            assert!(apart, "{what} in {window:?}: {name} is over {other}");
        }
    }
}

fn shown(
    theme: &'static Theme,
    window: (f32, f32),
    cx: &mut TestAppContext,
) -> (gpui::Entity<Settings>, VisualTestContext) {
    no_buses();
    denial_look::set_theme(theme);
    let (view, mut cx) = super::test_window::open(cx);
    cx.simulate_resize(size(px(window.0), px(window.1)));
    view.update(&mut cx, |this, cx| {
        this.look.duration_scale = 0.0;
        this.look.theme = theme;
        cx.notify();
    });
    super::test_window::frame(&cx);
    (view, cx)
}

/// Back in a page's bar.
fn check_back(cx: &mut TestAppContext) {
    let least = least(denial_look::session_input());
    for (length, theme) in themes() {
        // The desktop's window has the list beside the page, and no Back.
        let window = WINDOWS[0];
        let (view, mut cx) = shown(theme, window, cx);
        view.update_in(&mut cx, |this, window, cx| {
            let page = super::catalog::page("style").expect("the page is there");
            this.open(super::Screen::Page(page), window, cx);
        });
        super::test_window::frame(&cx);
        let back = cx.debug_bounds("icon-back").expect("Back is drawn");
        // Its hit area may reach past the edge its glyph stands on.
        fits(&format!("Back, {length}"), &[("Back".into(), back)], window, least);
    }
    denial_look::set_theme(&DENIAL);
}

#[gpui::test]
fn back_can_be_answered_at_any_length(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_some() {
        check_back(cx);
    }
}

/// Set in the processes [`at_any_length`] starts.
const HERE: &str = "SETTINGS_LENGTHS";

fn check(cx: &mut TestAppContext) {
    let least = least(denial_look::session_input());
    for (length, theme) in themes() {
        for &window in windows(&length) {
            let (view, mut cx) = shown(theme, window, cx);
            for (name, dialog, fields) in dialogs() {
                view.update(&mut cx, |this, cx| this.show(dialog, cx));
                super::test_window::frame(&cx);
                let mut drawn = Vec::new();
                let inputs = view.read_with(&cx, |this, _| {
                    [&this.pin, &this.password, &this.current_pin, &this.new_pin, &this.pin_again]
                        .map(|input| input.entity_id())
                });
                for input in inputs {
                    let selector = format!("field-{input}").leak();
                    if let Some(bounds) = cx.debug_bounds(selector) {
                        drawn.push((format!("field {input}"), bounds));
                    }
                }
                assert_eq!(drawn.len(), fields, "{name}: its fields");
                for answer in ["button-cancel", "button-answer"] {
                    let bounds = cx.debug_bounds(answer).expect("an answer is drawn");
                    drawn.push((answer.to_owned(), bounds));
                }
                fits(&format!("{name}, {length}"), &drawn, window, least);
                view.update(&mut cx, |this, _| this.close_dialog());
                super::test_window::frame(&cx);
            }
        }
    }
    denial_look::set_theme(&DENIAL);
}

/// The answers to what an app may do, in the menu at their row.
fn check_permissions(cx: &mut TestAppContext) {
    let least = least(denial_look::session_input());
    for (length, theme) in themes() {
        for &window in windows(&length) {
            let (view, mut cx) = shown(theme, window, cx);
            let pick = Dialog::Pick {
                title: "Camera".into(),
                options: ["Ask", "Allow", "Never allow"].map(Into::into).into(),
                picked: 0,
                pick: Rc::new(|_, _, _, _| {}),
            };
            view.update(&mut cx, |this, cx| this.show(pick, cx));
            super::test_window::frame(&cx);
            let drawn: Vec<_> = ["option-0", "option-1", "option-2"]
                .into_iter()
                .map(|option| {
                    let bounds = cx.debug_bounds(option).expect("an answer is drawn");
                    (option.to_owned(), bounds)
                })
                .collect();
            fits(&format!("permission, {length}"), &drawn, window, least);
        }
    }
    denial_look::set_theme(&DENIAL);
}

#[gpui::test]
fn a_dialog_can_be_answered_at_any_length(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_some() {
        check(cx);
    }
}

#[gpui::test]
fn a_permission_can_be_answered_at_any_length(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_some() {
        check_permissions(cx);
    }
}

/// The theme and what a session is used with are a process's own, so the
/// tests above run in one for each input, apart from the others here.
#[test]
fn at_any_length() {
    if std::env::var_os(HERE).is_some() {
        return;
    }
    for profile in ["mobile", "desktop"] {
        let tests = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["can_be_answered_at_any_length", "--test-threads=1"])
            .env("DENIAL_SHELL_PROFILE", profile)
            .env(HERE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&tests.stdout);
        let passed = tests.status.success() && said.contains("3 passed");
        assert!(passed, "{profile}: {said}");
    }
}
