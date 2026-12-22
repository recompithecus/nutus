use serde_json::json;

use crate::theme::{self, DENIAL, Fill, Input, Metric, Steps, Tier};
use crate::{Look, palette};

#[test]
fn denial_is_the_default_and_looks_as_before() {
    let none = Look::from_settings(&json!({}));
    let named = Look::from_settings(&json!({"appearance": {"theme": "denial"}}));
    for look in [&none, &named] {
        assert_eq!(look.theme.id, "denial");
        assert_eq!(look.palette, palette::DARK);
        assert_eq!(look.on_accent, crate::on(look.accent));
    }
    // The radii of Denial's own look, as the constants gave them.
    let radius = none.group_radius();
    assert_eq!(
        radius,
        crate::nested_radius(none.interface_radius, crate::INSET)
            .max(none.interface_radius * crate::GROUP_SHARE)
    );
    assert_eq!(none.group_radius_for(Input::Pointer), radius);
    assert_eq!(
        none.nested(radius, crate::INSET),
        crate::nested_radius(radius, crate::INSET)
    );
}

#[test]
fn an_unknown_theme_falls_back_to_denial() {
    let look = Look::from_settings(&json!({"appearance": {"theme": "no-such-look"}}));
    assert_eq!(look.theme.id, DENIAL.id);
    assert!(theme::by_id("no-such-look").is_none());
    assert_eq!(theme::by_id("denial"), Some(&DENIAL));
}

#[test]
fn every_theme_has_its_own_id_and_reads() {
    let all: Vec<_> = theme::themes().collect();
    for (ix, theme) in all.iter().enumerate() {
        assert!(
            all[..ix].iter().all(|other| other.id != theme.id),
            "{} twice",
            theme.id
        );
        for palette in [theme.dark, theme.light] {
            for surface in [
                palette.canvas,
                palette.raised,
                palette.control,
                palette.panel,
            ] {
                assert!(
                    crate::contrast(palette.foreground, surface) >= 7.0,
                    "{}",
                    theme.id
                );
                assert!(
                    crate::contrast(palette.secondary, surface) >= 4.5,
                    "{}",
                    theme.id
                );
            }
            assert!(
                crate::contrast(palette.tertiary, palette.raised) >= 4.5,
                "{}",
                theme.id
            );
        }
    }
}

#[test]
fn a_fill_is_ink_a_tier_or_the_accent() {
    let dark = palette::DARK;
    assert_eq!(Fill::Ink(0.16).resolve(&dark, 1), (dark.foreground, 0.16));
    assert_eq!(
        Fill::Tier(Tier::Control).resolve(&dark, 1),
        (dark.control, 1.0)
    );
    assert_eq!(Fill::Accent.resolve(&dark, 0xD0BCFF), (0xD0BCFF, 1.0));
    assert_eq!(Fill::Clear.resolve(&dark, 1).1, 0.0);
}

#[test]
fn steps_are_shares_of_one_unit() {
    let steps = Steps::of(Metric::new(22.0, 12.0));
    assert_eq!(steps.xs, Metric::new(5.5, 3.0));
    assert_eq!(steps.s.at(Input::Pointer), 6.0);
    assert_eq!(steps.xl.at(Input::Touch), 44.0);
    assert_eq!(Metric::shell(9.0, 18.0), Metric::new(10.0, 20.0));
}

#[test]
fn a_set_accent_follows_the_theme() {
    let mut look = Look::from_settings(&json!({}));
    look.set_accent(0x112233);
    assert_eq!(look.chosen_accent, 0x112233);
    assert_eq!(look.accent, 0x112233);
    assert_eq!(look.on_accent, crate::on(0x112233));
}

#[test]
fn every_theme_offers_accents_with_names_of_their_own() {
    for theme in theme::themes() {
        assert!(!theme.accents.is_empty(), "{}", theme.id);
        for (ix, (name, _)) in theme.accents.iter().enumerate() {
            assert!(
                theme.accents[..ix].iter().all(|(other, _)| other != name),
                "{}: {name} twice",
                theme.id
            );
        }
    }
    assert_eq!(DENIAL.accents.len(), 6);
}
