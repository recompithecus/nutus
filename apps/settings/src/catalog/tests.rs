//! The catalog's own checks: keys, sources and the pages' contents.

use super::*;

#[test]
fn keys_are_unique_and_start_with_their_page() {
    set_monitor(true);
    let mut keys = std::collections::HashSet::new();
    for (page, _, item) in items() {
        assert!(keys.insert(item.key), "{} twice", item.key);
        assert_eq!(item.key.split('.').next(), Some(page.id), "{}", item.key);
    }
}

#[test]
fn defaults_are_options() {
    set_monitor(true);
    for (_, _, item) in items() {
        match item.kind {
            Kind::Segmented(options, start) | Kind::Choice(options, start) => {
                assert!(start < options.len(), "{}", item.key)
            }
            Kind::Slider(start) => assert!((0.0..=1.0).contains(&start), "{}", item.key),
            _ => {}
        }
        if let (
            Source::Words(_, words),
            Kind::Segmented(options, _) | Kind::Choice(options, _),
        ) = (item.source, &item.kind)
        {
            assert_eq!(words.len(), options.len(), "{}", item.key);
        }
    }
}

#[test]
fn the_monitor_page_keeps_the_phone_screen_on_by_default() {
    set_monitor(true);
    let (page, _, item) = items()
        .find(|(_, _, item)| item.key == "monitor.phoneScreen")
        .expect("monitor.phoneScreen");
    assert!(matches!(page.content, Content::Monitor(_)));
    assert!(matches!(item.kind, Kind::Toggle(true)));
    assert!(matches!(
        item.source,
        Source::Denial("power.phoneScreenWithMonitor")
    ));
}

#[test]
fn own_choices_match_their_tables() {
    let options = |key: &str| match items().find(|(_, _, item)| item.key == key) {
        Some((
            _,
            _,
            Item {
                kind: Kind::Choice(options, _),
                ..
            },
        )) => options.to_vec(),
        _ => panic!("{key}"),
    };
    let accents: Vec<&str> = ACCENTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(options("style.accent")[1..=ACCENTS.len()], accents[..]);
    assert_eq!(options("style.accent").last(), Some(&"Custom"));
    let delays: Vec<&str> = LOCK_DELAYS.iter().map(|(name, _)| *name).collect();
    assert_eq!(options("security.after")[..delays.len()], delays[..]);
    assert_eq!(options("security.after")[delays.len()..], ["Never"]);
}

#[test]
fn a_controller_wakes_the_screen_on_its_home_button_unless_told_otherwise() {
    let (page, section, item) = items()
        .find(|(_, _, item)| item.key == "power.gamepad")
        .expect("power.gamepad");
    assert_eq!(page.id, "power");
    assert_eq!(section.title, Some("Automatic idle actions"));
    assert!(matches!(
        item.kind,
        Kind::Choice(&["Home button", "Never", "Any button"], 0)
    ));
    assert!(matches!(
        item.source,
        Source::Words("power.gamepadWakesDisplay", &["home", "never", "any"])
    ));
}
