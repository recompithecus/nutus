//! A dialog's answers under GPUI's own dispatch: a press on the dialog's
//! button does what the dialog is for, and a press beside the dialog only
//! closes it. Every dialog answers through `answers` and `button`, so these
//! hold for all of them: Keep for a display change, Forget, Join, Unlock.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Modifiers, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext, point, px,
};

use super::{Dialog, Settings};

/// A confirmation whose answer sets `done`.
fn confirm(done: &Rc<Cell<bool>>) -> Dialog {
    let done = done.clone();
    Dialog::Confirm {
        title: "Forget the network?".into(),
        consequence: "Its password goes.".into(),
        action: "Forget",
        confirm: Rc::new(move |_, _, _| done.set(true)),
    }
}

/// Points both D-Bus buses at a socket that is not there, once per test
/// process: Settings follows NetworkManager, UPower, BlueZ and more, and
/// without a bus each follower gives up at once, so no test touches the
/// machine's services.
fn no_buses() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let nowhere = "unix:path=/nonexistent/settings-test-bus";
        // SAFETY: set before the first Settings is built, and read through
        // std::env (by zbus), whose lock orders it with other readers.
        unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", nowhere);
            std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", nowhere);
        }
    });
}

/// Settings on its home screen with `dialog` up, drawn.
fn shown(
    dialog: Dialog,
    cx: &mut TestAppContext,
) -> (gpui::Entity<Settings>, &mut VisualTestContext) {
    no_buses();
    // The followers still do real I/O, which wakes the test scheduler from
    // other threads (zbus connects on `blocking`'s pool); GPUI's tests
    // allow that with parking.
    cx.executor().allow_parking();
    let (view, cx) = cx.add_window_view(|window, cx| Settings::new(None, false, None, window, cx));
    view.update(cx, |this, cx| this.show(dialog, cx));
    cx.run_until_parked();
    (view, cx)
}

/// A finger's tap at `at`: down and up in place, as a touchscreen sends it.
fn tap(at: gpui::Point<gpui::Pixels>, cx: &mut VisualTestContext) {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: at,
            ..Default::default()
        });
    }
    cx.run_until_parked();
}

#[gpui::test]
fn a_click_on_the_dialogs_answer_answers_it(cx: &mut TestAppContext) {
    let done = Rc::new(Cell::new(false));
    let (view, cx) = shown(confirm(&done), cx);
    let answer = cx
        .debug_bounds("button-answer")
        .expect("the dialog's answer is drawn");
    cx.simulate_click(answer.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(done.get(), "the answer did not confirm the dialog");
    view.read_with(cx, |this, _| assert!(this.dialog.is_none()));
}

#[gpui::test]
fn a_tap_on_the_dialogs_answer_answers_it(cx: &mut TestAppContext) {
    let done = Rc::new(Cell::new(false));
    let (view, cx) = shown(confirm(&done), cx);
    let answer = cx
        .debug_bounds("button-answer")
        .expect("the dialog's answer is drawn");
    tap(answer.center(), cx);
    assert!(done.get(), "the tap did not confirm the dialog");
    view.read_with(cx, |this, _| assert!(this.dialog.is_none()));
}

#[gpui::test]
fn a_tap_beside_the_dialog_only_closes_it(cx: &mut TestAppContext) {
    let done = Rc::new(Cell::new(false));
    let (view, cx) = shown(confirm(&done), cx);
    tap(point(px(20.), px(20.)), cx);
    assert!(!done.get(), "a tap beside the dialog confirmed it");
    view.read_with(cx, |this, _| assert!(this.dialog.is_none()));
}

#[gpui::test]
fn cancel_closes_the_dialog_without_its_action(cx: &mut TestAppContext) {
    let done = Rc::new(Cell::new(false));
    let (view, cx) = shown(confirm(&done), cx);
    let cancel = cx
        .debug_bounds("button-cancel")
        .expect("the dialog's Cancel is drawn");
    tap(cancel.center(), cx);
    assert!(!done.get(), "Cancel confirmed the dialog");
    view.read_with(cx, |this, _| assert!(this.dialog.is_none()));
}

/// The keyring's PIN dialog answers only once its fields hold something:
/// an empty answer neither runs the move nor closes the dialog.
#[gpui::test]
fn the_keyring_pin_dialog_waits_for_its_fields(cx: &mut TestAppContext) {
    use super::keyring_pin::Ask;
    for ask in [Ask::Move, Ask::MoveOther, Ask::Create, Ask::Follow, Ask::Back] {
        let (view, cx) = shown(Dialog::KeyringPin { ask, error: None }, cx);
        let answer = cx
            .debug_bounds("button-answer")
            .expect("the dialog's answer is drawn");
        tap(answer.center(), cx);
        view.read_with(cx, |this, _| {
            assert!(
                matches!(this.dialog, Some((Dialog::KeyringPin { .. }, _))),
                "{ask:?}: an empty answer closed the dialog"
            );
            assert!(!this.keyring_is_busy(), "{ask:?}: an empty answer ran");
        });
    }
}

/// While the keyring's work runs, nothing closes its dialog: Cancel is
/// off, and a tap beside it or Back leaves it up.
#[gpui::test]
fn a_running_keyring_dialog_stays_until_it_ends(cx: &mut TestAppContext) {
    use super::keyring_pin::Ask;
    let (view, cx) = shown(
        Dialog::KeyringPin {
            ask: Ask::Move,
            error: None,
        },
        cx,
    );
    view.update(cx, |this, cx| this.keyring_busy(true, cx));
    cx.run_until_parked();
    let cancel = cx
        .debug_bounds("button-cancel")
        .expect("the dialog's Cancel is drawn");
    tap(cancel.center(), cx);
    tap(point(px(20.), px(20.)), cx);
    view.update_in(cx, |this, window, cx| this.dismiss(window, cx));
    view.read_with(cx, |this, _| {
        assert!(
            matches!(this.dialog, Some((Dialog::KeyringPin { .. }, _))),
            "the running dialog closed"
        )
    });
    view.update(cx, |this, cx| this.keyring_busy(false, cx));
    view.update_in(cx, |this, window, cx| this.dismiss(window, cx));
    view.read_with(cx, |this, _| assert!(this.dialog.is_none(), "it closes once it ends"));
}
