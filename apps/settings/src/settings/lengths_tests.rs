//! A theme's lengths at nothing and at their most: a dialog's fields and
//! answers stay large enough to hit, apart from each other and in the window,
//! on the smallest phone too.

use std::rc::Rc;

use denial_look::theme::Theme;
use denial_look::{Input, Look};
use denial_look_gpui::reach::out_of_reach;
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::json;

use super::{Dialog, Settings};

/// The windows they are laid out in: a small phone, and the desktop's.
const WINDOWS: [(f32, f32); 2] = [(360.0, 640.0), (1000.0, 720.0)];

/// Settings in one window, which takes every theme in turn as a live change
/// brings it: opening one for each takes far longer than drawing it.
struct Shown {
    view: Entity<Settings>,
    cx: VisualTestContext,
    wrong: Vec<String>,
}

impl Shown {
    fn new(cx: &mut TestAppContext) -> Self {
        let (view, cx) = super::test_window::open(cx);
        let wrong = Vec::new();
        Self { view, cx, wrong }
    }

    /// Calls `check` with each theme in use and its name, in each window.
    /// One length out of hand is tried on the small phone alone.
    fn at_every_length(&mut self, check: impl Fn(&mut Self, &str, (f32, f32))) {
        let themes = denial_look::themes_of_every_length();
        for window in WINDOWS {
            self.cx.simulate_resize(size(px(window.0), px(window.1)));
            for (length, theme) in &themes {
                if window == WINDOWS[0] || !length.contains('.') {
                    self.wear(theme);
                    check(self, length, window);
                }
            }
        }
        let wrong = &self.wrong;
        assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Keeps what is wrong with `controls`, which `what` must have.
    fn reach(&mut self, what: &str, controls: &[&'static str], window: (f32, f32)) {
        let mut drawn = Vec::new();
        for &control in controls {
            match self.cx.debug_bounds(control) {
                Some(bounds) => drawn.push((control, bounds)),
                None => self.wrong.push(format!("{what} in {window:?}: no {control}")),
            }
        }
        self.wrong.extend(out_of_reach(what, &drawn, window));
    }

    fn wear(&mut self, theme: &'static Theme) {
        let mut look = Look::from_settings(&json!({}));
        look.duration_scale = 0.0;
        look.theme = theme;
        self.view.update(&mut self.cx, |this, cx| this.receive_look(look, cx));
        self.frame();
    }

    fn show(&mut self, dialog: Dialog) {
        self.view.update(&mut self.cx, |this, cx| this.show(dialog, cx));
        self.frame();
    }

    fn close(&mut self) {
        self.view.update(&mut self.cx, |this, _| this.close_dialog());
        self.frame();
    }

    fn frame(&self) {
        super::test_window::frame(&self.cx);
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
        ("a SIM's PIN", Dialog::Pin { slot: 1, error }, 1),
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


/// Back in a page's bar.
#[gpui::test]
fn alone_back_can_be_answered(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    let mut shown = Shown::new(cx);
    // Without motion, so the page is not still on its way in.
    shown.wear(&denial_look::theme::DENIAL);
    shown.view.update_in(&mut shown.cx, |this, window, cx| {
        let page = super::catalog::page("style").expect("the page is there");
        this.open(super::Screen::Page(page), window, cx);
    });
    shown.at_every_length(|shown, length, window| {
        // The desktop's window has the list beside the page, and no Back.
        if window == WINDOWS[0] {
            shown.reach(&format!("Back, {length}"), &["icon-back"], window);
        }
    });
}

#[gpui::test]
fn alone_a_dialog_can_be_answered(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    let mut shown = Shown::new(cx);
    let inputs = shown.view.read_with(&shown.cx, |this, _| {
        [&this.pin, &this.password, &this.current_pin, &this.new_pin, &this.pin_again]
            .map(|input| &*format!("field-{}", input.entity_id()).leak())
    });
    shown.at_every_length(|shown, length, window| {
        for (name, dialog, fields) in dialogs() {
            shown.show(dialog);
            let mut controls = inputs.to_vec();
            controls.retain(|input| shown.cx.debug_bounds(input).is_some());
            assert_eq!(controls.len(), fields, "{name}: its fields");
            controls.extend(["button-cancel", "button-answer"]);
            shown.reach(&format!("{name}, {length}"), &controls, window);
            shown.close();
        }
    });
}

/// The answers to what an app may do, in the menu at their row.
#[gpui::test]
fn alone_a_permission_can_be_answered(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    let mut shown = Shown::new(cx);
    shown.at_every_length(|shown, length, window| {
        shown.show(Dialog::Pick {
            title: "Camera".into(),
            options: ["Ask", "Allow", "Never allow"].map(Into::into).into(),
            picked: 0,
            pick: Rc::new(|_, _, _, _| {}),
        });
        let answers = ["option-0", "option-1", "option-2"];
        shown.reach(&format!("permission, {length}"), &answers, window);
        shown.close();
    });
}

/// The tests above, once for a finger and once for a pointer.
#[test]
fn at_any_length() {
    if denial_look::alone().is_none() {
        let inputs = [Input::Touch, Input::Pointer];
        denial_look::run_alone("settings::lengths_tests::alone_", 3, &inputs);
    }
}
