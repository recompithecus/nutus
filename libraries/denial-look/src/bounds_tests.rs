use serde_json::{Value, json};

use crate::theme::{DENIAL, Theme};
use crate::theme_file::ThemeFile;

/// The theme a file with `apps` gives.
fn given(apps: Value) -> &'static Theme {
    let file = json!({"format": 1, "id": "nil", "apps": apps}).to_string();
    let parsed = ThemeFile::parse("nil", file.as_bytes()).expect("the file is read");
    parsed.apps.expect("it has a section for the apps").leak()
}

use super::theme_at_every_length as all_at;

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

#[test]
fn back_fits_its_bar_whichever_length_is_out_of_hand() {
    for (what, theme) in super::themes_of_every_length() {
        let sizes = &theme.sizes;
        assert!(sizes.bar.touch >= sizes.target.touch, "{what}");
        assert!(sizes.bar.pointer >= sizes.target.pointer, "{what}");
    }
}

#[test]
fn what_cannot_be_used_still_shows() {
    let sets = [
        json!({"states": {"disabled": 0}}),
        json!({"states": {"disabled": 0, "control": {"kind": "ink", "alpha": 1}}}),
        json!({"states": {"disabled": 0.1, "control": "secondary"}}),
    ];
    for set in sets {
        let theme = given(set.clone());
        for palette in [&theme.dark, &theme.light] {
            let faint = |ink| crate::lerp_rgb(palette.raised, ink, theme.states.disabled);
            let ratio = crate::contrast(faint(palette.foreground), palette.raised);
            assert!(ratio >= crate::FAINT_READS, "{set}: {ratio:.2}:1");
        }
    }
    let half = given(json!({"states": {"disabled": 0.5}}));
    assert_eq!(half.states.disabled, 0.5);
}

#[test]
fn a_switch_s_knob_always_travels() {
    let own = DENIAL.sizes;
    let share = |width: f32, height: f32| (width - height) / width;
    let denial = share(own.switch_width.touch, own.switch_height.touch);
    for (width, height) in [(28, 32), (32, 32), (0, 0), (60, 60), (28, 16)] {
        let theme = given(json!({"sizes": {"switchWidth": width, "switchHeight": height}}));
        let sizes = theme.sizes;
        for (width, height) in [
            (sizes.switch_width.touch, sizes.switch_height.touch),
            (sizes.switch_width.pointer, sizes.switch_height.pointer),
        ] {
            let share = share(width, height);
            assert!(share >= 0.4, "{width} by {height}: {share}");
            assert!(width <= 60.0);
        }
    }
    let theme = given(json!({"sizes": {"switchWidth": 32, "switchHeight": 32}}));
    let sizes = theme.sizes;
    let travel = share(sizes.switch_width.touch, sizes.switch_height.touch);
    assert!((travel - denial).abs() < 0.001);
    // A quiet theme's own, 58 by 34, stays as it is.
    let theme = given(json!({"sizes": {"switchWidth": 51.555557, "switchHeight": 30.222221}}));
    assert_eq!(theme.sizes.switch_width.touch, 51.555557);
}
