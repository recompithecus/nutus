//! What `installed_faces.rs` says is none is one in another app.

mod common;

use denial_look_gpui::{Faces, package_faces, ui_font};
use gpui::TestAppContext;

#[gpui::test]
fn an_app_may_take_a_package_s_fonts(cx: &mut TestAppContext) {
    let look = common::look_with_a_package();
    cx.update(|cx| ui_font(&look, Faces::Packages, cx));
    assert_eq!(package_faces(), 1);
}
