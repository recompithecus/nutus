//! Replace, at any length a theme gives: large enough to hit and in the
//! window, and the name beside it too.

use denial_look::theme::DENIAL;
use denial_look::{Input, Look};
use gpui::{TestAppContext, TestBackgroundExecutorExt, px, size};
use serde_json::json;

use super::FileChooser;
use crate::dialog::link::Link;
use crate::dialog::{Frame, Receive};

/// Denial's own button is lower than a finger's 48.
fn least(input: Input) -> f32 {
    DENIAL.sizes.segment.at(input).min(match input {
        Input::Touch => 48.0,
        Input::Pointer => 24.0,
    })
}

#[gpui::test]
fn replace_can_be_answered_at_any_length(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("notes.txt"), "kept").unwrap();
    let at = denial_look::theme_at_every_length;
    for theme in [&DENIAL, at(0.0), at(10_000.0)] {
        for (phone, window) in [(true, (360., 640.)), (false, (900., 600.))] {
            let (view, mut cx) = cx.add_window_view(|window, cx| {
                let mut look = Look::from_settings(&json!({}));
                look.theme = theme;
                look.duration_scale = 0.0;
                FileChooser::new(Frame::plain(look, phone), Link::loose(), window, cx)
            });
            cx.simulate_resize(size(px(window.0), px(window.1)));
            let asked = json!({
                "type": "request",
                "mode": "save",
                "title": "Save",
                "name": "notes.txt",
                "folder": folder.path(),
            });
            view.update_in(&mut cx, |this, window, cx| {
                this.receive(asked, window, cx);
                this.armed = true;
                cx.notify();
            });
            cx.run_until_parked_with_frame();
            let input = if phone { Input::Touch } else { Input::Pointer };
            for (name, least) in [("accept", least(input)), ("name-field", least(input))] {
                let bounds = cx.debug_bounds(name).expect("it is drawn");
                let what = format!("{name} in {window:?}, {}: {bounds:?}", theme.id);
                assert!(bounds.size.height >= px(least - 0.01), "{what}");
                assert!(bounds.size.width >= px(least - 0.01), "{what}");
                assert!(bounds.left() >= px(0.) && bounds.top() >= px(0.), "{what}");
                assert!(bounds.right() <= px(window.0 + 0.01), "{what}");
                assert!(bounds.bottom() <= px(window.1 + 0.01), "{what}");
            }
        }
    }
}
