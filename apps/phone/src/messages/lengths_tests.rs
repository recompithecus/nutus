//! A theme's lengths at nothing and at their most: what answers a question
//! and what sends stays large enough to hit, apart and in the window.

use denial_look::theme::Theme;
use denial_look::{Input, Look};
use denial_look_gpui::motion::Overlay as OverlayMotion;
use denial_look_gpui::reach::out_of_reach;
use gpui::{Context, TestAppContext, TestBackgroundExecutorExt, px, size};

use super::{Confirm, Messages, Overlay};
use crate::calls::Calls;
use crate::instance::Asked;

const PEER: &str = "+15550100";

/// Each question, and the conversation without one.
fn scenes() -> [(&'static str, Option<Confirm>); 4] {
    [
        ("Delete a message", Some(Confirm::DeleteMessage(1))),
        (
            "Delete a conversation",
            Some(Confirm::DeleteConversation(PEER.into())),
        ),
        ("Block someone", Some(Confirm::Block(PEER.into()))),
        ("A conversation", None),
    ]
}

/// Without the window's own arrival, begun with motion, and what is over it.
fn afresh(this: &mut Messages, cx: &mut Context<Messages>) {
    this.arrival.clock = this.look.tween(0);
    this.overlay = OverlayMotion::default();
    cx.notify();
}

fn worn(theme: &'static Theme) -> Look {
    let mut look = Look::from_settings(&Default::default());
    look.duration_scale = 0.0;
    look.theme = theme;
    look
}

#[gpui::test]
fn alone_messages_can_be_answered(cx: &mut TestAppContext) {
    if denial_look::alone().is_none() {
        return;
    }
    cx.executor().allow_parking();
    let in_window = match denial_look::session_input() {
        Input::Touch => (360.0, 640.0),
        Input::Pointer => (1000.0, 720.0),
    };
    let asked = Asked::Conversation(PEER.into());
    let (view, mut cx) = cx.add_window_view(|window, cx| Calls::new(asked, false, window, cx));
    cx.simulate_resize(size(px(in_window.0), px(in_window.1)));
    let messages = view.read_with(&cx, |calls, _| calls.messages.clone());
    let mut wrong = Vec::new();
    for (length, theme) in denial_look::themes_of_every_length() {
        for (what, confirm) in scenes() {
            let controls: &[&'static str] = match confirm {
                Some(_) => &["button-cancel", "button-confirm"],
                None => &["send"],
            };
            view.update(&mut cx, |calls, cx| calls.wear(worn(theme), cx));
            messages.update(&mut cx, |this, cx| {
                afresh(this, cx);
                if let Some(confirm) = confirm {
                    this.show(Overlay::Confirm(confirm), cx);
                }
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
        denial_look::run_alone("messages::lengths_tests::alone_", 1, &inputs);
    }
}
