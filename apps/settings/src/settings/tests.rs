use super::Screen;

#[test]
fn android_apps_open_by_their_package() {
    assert!(matches!(
        Screen::named("android-app:org.example.Maps"),
        Some(Screen::AndroidApp { package }) if package.as_ref() == "org.example.Maps"
    ));
    assert!(Screen::named("android-app:").is_none());
    assert!(matches!(Screen::named("charging"), Some(Screen::Charging { .. })));
}
