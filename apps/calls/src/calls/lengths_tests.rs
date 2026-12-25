//! A theme's lengths at nothing and at their most: what answers a call, ends
//! one, dials and confirms stays large enough to hit, apart and in the window.

use std::time::Instant;

use denial_look::theme::Theme;
use denial_look::{Input, Look};
use denial_look_gpui::reach::out_of_reach;
use gpui::{Context, TestAppContext, TestBackgroundExecutorExt, Window, px, size};

use super::{Calls, Confirm, Overlay, Phase, Screen};

const PEER: &str = "+15550100";

/// Sets up what is drawn.
type Scene = fn(&mut Calls, &mut Window, &mut Context<Calls>);

/// Each scene with the controls it must keep in reach.
const SCENES: [(&str, Scene, &[&str]); 5] = [
    (
        "Delete a call",
        |this, _, cx| this.show(Overlay::Confirm(Confirm::DeleteCall(1)), cx),
        &["button-cancel", "button-confirm"],
    ),
    (
        "A call that rings",
        |this, window, cx| this.ring(PEER.into(), true, Some(1), window, cx),
        &["button-decline", "button-answer"],
    ),
    (
        "A call",
        |this, window, cx| talking(this, false, window, cx),
        &[
            "control-mute",
            "control-keypad",
            "control-speaker",
            "control-hold",
            "control-message",
            "control-details",
            "button-end",
        ],
    ),
    (
        "A call's keypad",
        |this, window, cx| talking(this, true, window, cx),
        &["button-end", "button-hide-keypad"],
    ),
    (
        "The keypad",
        |this, _, _| {
            this.screen = Screen::Keypad;
            this.typed = "5550100".into();
        },
        &["button-dial", "button-backspace"],
    ),
];

fn talking(this: &mut Calls, keypad: bool, window: &mut Window, cx: &mut Context<Calls>) {
    this.ring(PEER.into(), false, Some(1), window, cx);
    if let Some(live) = this.live.as_mut() {
        live.phase = Phase::Connected(Instant::now());
        live.keypad = keypad;
    }
}

/// Back on Recents, with no call and nothing over it, in `theme`.
fn afresh(this: &mut Calls, theme: &'static Theme, cx: &mut Context<Calls>) {
    let mut look = Look::from_settings(&Default::default());
    look.duration_scale = 0.0;
    look.theme = theme;
    this.take_look(look, cx);
    this.live = None;
    this.overlay = None;
    this.typed.clear();
    this.screen = Screen::Recents;
    this.trail.clear();
    // The window's own arrival, begun with motion, is over.
    this.arrival.clock = this.look.tween(0);
    this.arrival.leaving = None;
}

#[gpui::test]
fn alone_calls_can_be_answered(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    cx.executor().allow_parking();
    let in_window = match denial_look::session_input() {
        Input::Touch => (360.0, 640.0),
        Input::Pointer => (1000.0, 720.0),
    };
    let (view, mut cx) = cx.add_window_view(|window, cx| Calls::new(None, window, cx));
    cx.simulate_resize(size(px(in_window.0), px(in_window.1)));
    let mut wrong = Vec::new();
    for (length, theme) in denial_look::themes_of_every_length() {
        for (what, scene, controls) in SCENES {
            view.update_in(&mut cx, |this, window, cx| {
                afresh(this, theme, cx);
                scene(this, window, cx);
                this.arrival.clock = this.look.tween(0);
                this.arrival.leaving = None;
                cx.notify();
            });
            cx.run_until_parked_with_frame();
            let mut drawn = Vec::new();
            for &control in controls {
                match cx.debug_bounds(control) {
                    Some(bounds) => drawn.push((control, bounds)),
                    None => wrong.push(format!("{what}, {length}: no {control}")),
                }
            }
            wrong.extend(out_of_reach(&format!("{what}, {length}"), &drawn, in_window));
        }
    }
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// The test above, once for a finger and once for a pointer.
#[test]
fn at_any_length() {
    if denial_look::alone().is_none() {
        let inputs = [Input::Touch, Input::Pointer];
        denial_look::run_alone("calls::lengths_tests::alone_", 1, &inputs);
    }
}
