//! A change of look reaches every text field, an open dialog's too.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use denial_look::Look;
use denial_look_gpui::input::TextInput;
use gpui::{AppContext, Entity, TestAppContext};
use serde_json::json;

use crate::settings::{dialog_tests::no_buses, test_window};

/// A field is told of its colours by `restyle`, which notifies it.
#[gpui::test]
fn a_change_of_look_reaches_the_fields_of_an_open_pin_dialog(cx: &mut TestAppContext) {
    no_buses();
    let (view, mut cx) = test_window::open(cx);
    let look = |scheme: &str| {
        let settings = json!({"appearance": {"colorSchemePreference": scheme}});
        Look::from_settings(&settings)
    };
    let told = Rc::<RefCell<BTreeSet<&'static str>>>::default();
    let later = view.update(&mut cx, |this, cx| {
        this.show(super::super::Dialog::ChangePin { error: None }, cx);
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
