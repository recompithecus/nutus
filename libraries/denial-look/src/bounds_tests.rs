use serde_json::{Value, json};

use crate::theme::{DENIAL, Theme};
use crate::theme_file::{ThemeFile, apps_section};

/// The theme a file with `apps` gives.
fn given(apps: Value) -> &'static Theme {
    let file = json!({"format": 1, "id": "nil", "apps": apps}).to_string();
    let parsed = ThemeFile::parse("nil", file.as_bytes()).expect("the file is read");
    parsed.apps.expect("it has a section for the apps").leak()
}

/// Every length and text size at `length`, or at the nearest the format has.
fn all_at(length: f64) -> &'static Theme {
    let section = apps_section(&DENIAL);
    let fields = |part: &str, value: f64| -> Value {
        let keys = section[part].as_object().unwrap().keys();
        keys.map(|key| (key.clone(), json!(value))).collect()
    };
    given(json!({
        "sizes": fields("sizes", length),
        "space": fields("space", length),
        "typeScale": fields("typeScale", length.clamp(1.0, 200.0)),
        "radii": {"base": length, "groupInset": length, "min": length},
        "elevation": {"hairline": length, "floating": {"offset": length, "blur": length}},
        "timing": {"launchRise": length, "arriveRise": length},
    }))
}

#[test]
fn denial_is_within_its_bounds() {
    assert!(DENIAL.bounded() == DENIAL);
}

#[test]
fn a_control_of_no_size_is_raised_to_what_can_be_hit() {
    let theme = given(json!({"sizes": {"field": 0, "target": 0}}));
    for size in [theme.sizes.field, theme.sizes.target] {
        assert_eq!((size.touch, size.pointer), (48.0, 24.0));
    }
}

#[test]
fn every_length_at_nothing_leaves_controls_and_text() {
    let theme = all_at(0.0);
    let sizes = &theme.sizes;
    for size in [sizes.target, sizes.field, sizes.option, sizes.bar] {
        assert!(size.touch >= 48.0 && size.pointer >= 24.0, "{size:?}");
    }
    assert!(theme.space.row_floor.touch >= 48.0 && theme.space.row_floor.pointer >= 24.0);
    // Denial's own segment is lower than 48.
    assert!(sizes.segment.touch >= DENIAL.sizes.segment.touch);
    assert!(theme.type_scale.title.touch >= 12.0);
    assert!(theme.type_scale.caption.pointer >= 9.0);
}

#[test]
fn every_length_at_its_most_leaves_room_for_the_rest() {
    let theme = all_at(10_000.0);
    let sizes = &theme.sizes;
    for size in [sizes.target, sizes.field, sizes.option, sizes.segment] {
        assert!(size.touch <= 64.0 && size.pointer <= 48.0, "{size:?}");
    }
    assert!(sizes.knob.touch <= sizes.switch_height.touch);
    assert!(theme.type_scale.title.touch <= 20.0);
    // A highlight set in from both sides of the lowest row still shows.
    assert!(2.0 * theme.space.highlight.pointer < sizes.target.pointer);
}
