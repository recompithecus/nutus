//! The sheet's switches under GPUI's own dispatch: a tap changes the one
//! setting behind them.

use gpui::{Modifiers, TestAppContext, VisualTestContext};

use super::*;
use crate::settings::test_window;

fn tap(selector: &'static str, cx: &mut VisualTestContext) {
    let row = cx.debug_bounds(selector).expect("the row is drawn");
    cx.simulate_click(row.center(), Modifiers::none());
    test_window::frame(cx);
}

#[gpui::test]
fn the_sheets_switches_change_the_app(cx: &mut TestAppContext) {
    crate::settings::dialog_tests::no_buses();
    let (view, ref mut cx) = test_window::open(cx);
    let id = "radio.desktop";
    view.update(cx, |this, cx| {
        // No service here: its follower would empty the list again.
        this._data_apps = gpui::Task::ready(());
        let app = App {
            back: 300 * pace::MB,
            ..App::new(id)
        };
        this.data_apps.policy.apps = vec![app];
        this.restock_data_apps();
        this.show_data_app(id.into(), cx);
    });
    test_window::frame(cx);
    let app = |cx: &mut VisualTestContext| {
        view.read_with(cx, |this, _| this.data_apps.row(id).unwrap().app.clone())
    };
    tap("row-app-unrestricted", cx);
    assert_eq!(app(cx).background, Background::Always);
    tap("row-app-background", cx);
    assert_eq!(app(cx).background, Background::Never);
    // Greyed: nothing happens.
    tap("row-app-unrestricted", cx);
    assert_eq!(app(cx).background, Background::Never);
    tap("row-app-background", cx);
    assert_eq!(app(cx).background, Background::Follow);
    tap("row-app-limit", cx);
    assert_eq!(app(cx).limit, 500 * pace::MB);
    tap("row-app-mobile", cx);
    assert!(!app(cx).mobile);
    view.read_with(cx, |this, _| assert!(this.dialog.is_open()));
}
