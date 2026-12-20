//! Droidloom's processes and windows as asama shows them.
use super::*;

fn rows(phone: &fixture::Phone, catalog: &desktop::Catalog) -> Vec<Group> {
    groups::collect(&phone.procs, phone.path(), &phone.windows, catalog, false)
}
/// The window droidloom-wayland makes for an Android task: its own PID, the
/// package as app_id, the launcher's label as title
/// (`graphics/droidloom-wayland/src/main.rs`, `set_app_id(package)`).
fn open_settings(phone: &mut fixture::Phone) {
    let window = serde_json::json!({"id":"40","pid":2853,"app_id":"com.android.settings",
        "title":"Settings","minimized":true,"paused":true});
    phone
        .windows
        .windows
        .push(serde_json::from_value(window).unwrap());
}
#[test]
fn packages_without_a_launcher_entry_are_android_system() {
    let phone = fixture::asama();
    let gs = rows(&phone, &fixture::catalog());
    let android: Vec<_> = gs.iter().filter(|g| g.kind == Kind::Android).collect();
    assert_eq!(android.len(), 2, "{android:#?}");
    let settings = android.iter().find(|g| g.name == "Settings").unwrap();
    assert_eq!(settings.pids, [4512]);
    assert_eq!(settings.app_id.as_deref(), Some("com.android.settings"));
    assert_eq!(settings.window, None);
    let system = android.iter().find(|g| g.id == ANDROID_SYSTEM).unwrap();
    assert_eq!(system.name, "Android system");
    // gms has no launcher entry; init, zygote, system_server and
    // surfaceflinger have no package at all.
    let mut pids = system.pids.clone();
    pids.sort();
    assert_eq!(pids, [2985, 3434, 3478, 3707, 4271]);
    assert!(system.targets.is_empty() && system.action(true).is_none());
    assert!(!gs.iter().any(|g| g.name.contains("android.gms")));
}
#[test]
fn a_droidloom_window_opens_its_package() {
    let mut phone = fixture::asama();
    open_settings(&mut phone);
    let gs = rows(&phone, &fixture::catalog());
    let settings = gs.iter().find(|g| g.pids == [4512]).unwrap();
    assert_eq!(
        (settings.kind, settings.name.as_str()),
        (Kind::Android, "Settings")
    );
    assert_eq!(settings.window.as_ref().unwrap().id, "40");
    assert!(settings.facts.paused);
    assert_eq!(settings.id, "window:40");
    // The bridge itself is not an app row.
    let bridge = gs.iter().find(|g| g.pids == [2853]).unwrap();
    assert_eq!(
        (bridge.kind, bridge.window.as_ref()),
        (Kind::Background, None)
    );
    // Without a launcher entry the window still makes the package an app.
    let gs = rows(&phone, &Default::default());
    let settings = gs.iter().find(|g| g.pids == [4512]).unwrap();
    assert_eq!(settings.name, "Settings");
    assert!(settings.window.is_some());
}
#[test]
fn only_windows_denial_pauses_say_paused() {
    let mut phone = fixture::asama();
    phone.windows.windows[0].paused = false;
    let gs = rows(&phone, &fixture::catalog());
    let reader = gs.iter().find(|g| g.pids == [12078]).unwrap();
    assert!(!reader.facts.paused);
    assert!(
        gs.iter()
            .filter(|g| g.window.is_none())
            .all(|g| !g.facts.paused)
    );
    assert!(
        gs.iter()
            .filter(|g| g.window.is_some() && g.pids != [12078])
            .all(|g| g.facts.paused)
    );
}
