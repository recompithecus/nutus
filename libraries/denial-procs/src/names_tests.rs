use super::*;
use crate::{Group, Kind, fixture, groups};

#[test]
fn wrappers_and_cut_names() {
    assert_eq!(unwrap(".pocket-reader-wrapped"), "pocket-reader");
    assert_eq!(unwrap("..foo-wrapped-wrapped"), "foo");
    assert_eq!(unwrap("chromium"), "chromium");
    let p = |name: &str| Proc {
        name: name.into(),
        ..Default::default()
    };
    // Nothing else to read: what is left of the kernel's name.
    assert_eq!(service(&p(".pocket-reader-"), None), "pocket-reader");
    assert_eq!(service(&p(".denial-tasks-w"), None), "denial-tasks");
    assert_eq!(service(&p("kworker/0:1"), None), "kworker/0:1");
}
#[test]
fn units_name_their_app() {
    assert_eq!(unit_app("pocket-reader.service"), Some("pocket-reader"));
    assert_eq!(
        unit_app("app-org.chromium.Chromium-8406.scope"),
        Some("org.chromium.Chromium")
    );
    assert_eq!(
        unit_app("denial-org.denialwm.Tasks-19270.scope"),
        Some("org.denialwm.Tasks")
    );
    assert_eq!(unit_app("denial-sh-15423-1.scope"), None);
    assert_eq!(unit_app("session-3.scope"), None);
    assert_eq!(unit_app("init.scope"), None);
    assert_eq!(unit_app("getty@tty1.service"), Some("getty"));
}
#[test]
fn programs_come_from_exe_then_arguments() {
    let phone = fixture::phone();
    let reader = phone.procs.iter().find(|p| p.pid == 12078).unwrap();
    assert_eq!(reader.name, ".pocket-reader-");
    assert_eq!(program(reader), Some("pocket-reader"));
    let unreadable = Proc {
        exe: None,
        ..reader.clone()
    };
    assert_eq!(program(&unreadable), Some("pocket-reader"));
    let launcher = Proc {
        exe: Some("/run/current-system/sw/bin/env".into()),
        cmdline: vec![],
        ..reader.clone()
    };
    assert_eq!(program(&launcher), None);
}
#[test]
fn exec_lines_past_env_find_the_program() {
    let catalog = fixture::catalog();
    assert_eq!(catalog.get("pocket-reader").unwrap().name, "Pocket Reader");
    assert_eq!(catalog.get("denial-markup").unwrap().name, "Markup");
    assert!(catalog.get("env").is_none());
    assert!(catalog.get("droidloomctl").is_none());
}
fn rows(catalog: &crate::desktop::Catalog) -> Vec<Group> {
    let phone = fixture::phone();
    groups::collect(&phone.procs, phone.path(), &phone.windows, catalog, false)
}
#[test]
fn phone_rows_never_show_a_cut_name() {
    let gs = rows(&fixture::catalog());
    let names: Vec<_> = gs.iter().map(|g| g.name.as_str()).collect();
    assert!(names.iter().all(|n| !n.starts_with('.')), "{names:?}");
    let reader = gs.iter().find(|g| g.pids == [12078]).unwrap();
    assert_eq!(
        (reader.kind, reader.name.as_str()),
        (Kind::App, "Pocket Reader")
    );
    assert_eq!(reader.window.as_ref().unwrap().id, "19");
    // One row per window; the two Chromium windows share pid 8406.
    let chromium: Vec<_> = gs.iter().filter(|g| g.pids == [8406]).collect();
    assert_eq!(chromium.len(), 2);
    assert!(chromium.iter().all(|g| g.name == "Chromium" && g.shared));
    let titles: Vec<_> = chromium
        .iter()
        .map(|g| g.window.as_ref().unwrap().title.as_deref().unwrap())
        .collect();
    assert!(titles.contains(&"Notebook"));
    assert!(titles.iter().any(|t| t.ends_with("- YouTube")));
    assert_eq!(gs.iter().filter(|g| g.name == "Markup").count(), 2);
    assert_eq!(gs.iter().find(|g| g.pids == [19270]).unwrap().name, "Tasks");
    let bridge = gs.iter().find(|g| g.pids == [2853]).unwrap();
    assert_eq!(
        (bridge.kind, bridge.window.as_ref()),
        (Kind::Background, None)
    );
}
#[test]
fn without_entries_a_title_then_the_unit_names_the_row() {
    let gs = rows(&Default::default());
    let reader = gs.iter().find(|g| g.pids == [12078]).unwrap();
    assert_eq!(reader.name, "Reader");
    let mut phone = fixture::phone();
    for w in &mut phone.windows.windows {
        w.title = None;
    }
    let gs = groups::collect(
        &phone.procs,
        phone.path(),
        &phone.windows,
        &Default::default(),
        false,
    );
    let name = |pid| &gs.iter().find(|g| g.pids == [pid]).unwrap().name;
    assert_eq!(name(12078), "pocket-reader");
    assert_eq!(name(15424), "denial-markup");
    assert_eq!(name(19270), "org.denialwm.Tasks");
}
