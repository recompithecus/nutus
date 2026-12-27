//! An app that took the system's fonts alone never gives GPUI a package's.

mod common;

use denial_look_gpui::{Faces, package_faces, trusted_font, ui_font};
use gpui::TestAppContext;

#[gpui::test]
fn an_app_with_the_system_s_fonts_never_has_a_package_s(cx: &mut TestAppContext) {
    let look = common::look_with_a_package();
    cx.update(|cx| {
        let font = ui_font(&look, Faces::Installed, cx);
        assert_eq!(font, trusted_font(&look, cx));
        assert_ne!(font.family, "Dusk Sans");
        assert_eq!(package_faces(), 0);
        // Whoever asks later in the process, with another choice too.
        ui_font(&look, Faces::Packages, cx);
        assert_eq!(package_faces(), 0);
    });
}
