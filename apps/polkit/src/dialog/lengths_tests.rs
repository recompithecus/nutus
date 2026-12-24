//! The password dialog, the permission dialog and the keyring's card at any
//! length a theme gives: what is typed into and what answers stays large
//! enough to hit, apart from the rest and in the window, at 360 by 640 too.

use denial_look::theme::DENIAL;
use denial_look::{Input, Look};
use gpui::{Bounds, Pixels, TestAppContext, TestBackgroundExecutorExt, Window, px, size};
use serde_json::{Value, json};

use super::link::Link;
use super::{Frame, Receive, access, keyring, prompt};

/// Set in the processes [`at_any_length`] starts.
const HERE: &str = "POLKIT_LENGTHS";

/// The least a finger or a pointer hits.
fn least() -> f32 {
    match denial_look::session_input() {
        Input::Touch => 48.0,
        Input::Pointer => 24.0,
    }
}

fn window() -> (f32, f32) {
    match denial_look::session_input() {
        Input::Touch => (360.0, 640.0),
        Input::Pointer => (520.0, 640.0),
    }
}

fn check(what: &str, drawn: &[(&str, Bounds<Pixels>)]) {
    let (width, height) = window();
    for (ix, (name, bounds)) in drawn.iter().enumerate() {
        let at = format!("{what}: {name} is {bounds:?}");
        assert!(bounds.size.height >= px(least() - 0.01), "{at}, too low");
        assert!(bounds.size.width >= px(least() - 0.01), "{at}, too narrow");
        assert!(bounds.left() >= px(0.) && bounds.top() >= px(0.), "{at}");
        assert!(bounds.right() <= px(width + 0.01), "{at}, out of the window");
        assert!(bounds.bottom() <= px(height + 0.01), "{at}, out of the window");
        for (other, beside) in &drawn[ix + 1..] {
            assert!(!bounds.intersects(beside), "{what}: {name} is over {other}");
        }
    }
}

/// Draws the dialog `build` makes in every theme, sends it `messages` and
/// measures its parts, named as the tests find them.
fn measure<V: Receive + gpui::Render>(
    what: &str,
    build: fn(Frame, Link, &mut Window, &mut gpui::Context<V>) -> V,
    messages: &[Value],
    parts: &[&'static str],
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    let phone = denial_look::session_input() == Input::Touch;
    for (length, theme) in denial_look::themes_of_every_length() {
        denial_look::set_theme(theme);
        let (view, mut cx) = cx.add_window_view(|window, cx| {
            let mut look = Look::from_settings(&json!({}));
            look.theme = theme;
            look.duration_scale = 0.0;
            build(Frame::plain(look, phone), Link::loose(), window, cx)
        });
        let (width, height) = window();
        cx.simulate_resize(size(px(width), px(height)));
        for message in messages {
            view.update_in(&mut cx, |this, window, cx| {
                this.receive(message.clone(), window, cx)
            });
        }
        cx.run_until_parked_with_frame();
        // The card asks for a window of its own height; here it has this one.
        cx.simulate_resize(size(px(width), px(height)));
        cx.run_until_parked_with_frame();
        let drawn: Vec<_> = parts
            .iter()
            .map(|part| {
                let bounds = cx.debug_bounds(part);
                (*part, bounds.unwrap_or_else(|| panic!("{what}: no {part}")))
            })
            .collect();
        check(&format!("{what}, lengths {length}"), &drawn);
    }
    denial_look::set_theme(&DENIAL);
}

#[gpui::test]
fn the_password_can_be_given(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let asked = json!({
        "type": "request",
        "message": "Authentication is required to restart \"denial-clockd.service\".",
        "identities": [{"uid": 1000, "name": "simon"}],
    });
    let prompt = json!({"type": "prompt", "prompt": 1, "text": "Password: ", "echo": false});
    let parts = ["reply", "cancel", "confirm"];
    measure("the password", prompt::Prompt::new, &[asked, prompt], &parts, cx);
}

#[gpui::test]
fn a_permission_can_be_given(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let asked = json!({
        "type": "request",
        "appId": "org.denialwm.Camera",
        "title": "Allow Camera to use the microphone?",
        "subtitle": "It records the sound of videos.",
        "choices": [{"id": "remember", "label": "Remember", "options": [], "initial": "true"}],
    });
    let parts = ["always", "once", "never", "decline"];
    measure("a permission", access::Access::new, &[asked], &parts, cx);
}

#[gpui::test]
fn the_keyring_can_be_opened(cx: &mut TestAppContext) {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let unlock = json!({"type": "request", "kind": "unlock", "word": "PIN", "prompt": 1});
    let parts = ["field-0", "cancel", "go"];
    measure("the keyring", keyring::Keyring::new, &[unlock], &parts, cx);
    let create = json!({"type": "request", "kind": "create", "prompt": 1});
    let parts = ["field-0", "other", "cancel", "go"];
    measure("a new keyring", keyring::Keyring::new, &[create], &parts, cx);
}

/// The theme and what a session is used with are a process's own, so the
/// tests above run in one for each input.
#[test]
fn at_any_length() {
    if std::env::var_os(HERE).is_some() {
        return;
    }
    for profile in ["mobile", "desktop"] {
        let tests = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["dialog::lengths_tests", "--test-threads=1"])
            .env("DENIAL_SHELL_PROFILE", profile)
            .env(HERE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&tests.stdout);
        let passed = tests.status.success() && said.contains("4 passed");
        assert!(passed, "{profile}: {said}");
    }
}
