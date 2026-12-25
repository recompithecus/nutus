use serde_json::json;

use crate::theme::{self, DENIAL, Fill, Input, Metric, Steps, Tier};
use crate::{Look, contrast, lerp_rgb, on, on_own_tint, palette};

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
    let lengths = Metric::shell_at(9.0, 18.0, 1.25);
    assert!((theme::as_shell_length(lengths.touch, 1.25) - 9.0).abs() < 1e-4);
    assert!((theme::as_shell_length(lengths.pointer, 1.25) - 18.0).abs() < 1e-4);
}

/// Shell lp on screen of a length in an app's own units, at App size
/// `apps_scale`: the app's zoom, and Denial's scale where it applies it.
fn on_screen(units: f32, surface: crate::Surface, apps_scale: f32) -> f32 {
    let denial = match surface {
        crate::Surface::Window => apps_scale,
        crate::Surface::Layer => 1.0,
    };
    units * crate::zoom_for(surface, apps_scale) * denial
}

#[test]
fn a_spec_title_is_a_web_title_over_the_ratio_at_every_app_size() {
    // A spec's row title of 20 shell lp at a ratio of 20/16 beside a web
    // page's 16 px title, which Denial draws at App size times 16 shell lp.
    let ratio = 20.0 / 16.0;
    let title = Metric::shell_at(20.0, 14.0, ratio).at(Input::Touch);
    for apps_scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
        let web = 20.0 / ratio * apps_scale;
        for surface in [crate::Surface::Window, crate::Surface::Layer] {
            let app = on_screen(title, surface, apps_scale);
            assert!(
                (app - web).abs() < 1e-3,
                "{surface:?} at {apps_scale}: {app} lp, web {web} lp"
            );
        }
    }
}

#[test]
fn every_theme_s_lengths_take_its_own_ratio() {
    // A conversion that leaves the ratio out draws a theme's spec that many
    // times too large; at App size `ratio` a spec length shows at its size.
    for theme in theme::themes() {
        let ratio = theme.app_text_ratio;
        assert!((1.0..=2.0).contains(&ratio), "{}: {ratio}", theme.id);
        for lp in [1.0, 20.0, 72.0, 760.0] {
            let units = theme::shell_length(lp, ratio);
            let shown = on_screen(units, crate::Surface::Window, ratio);
            assert!(
                (shown - lp).abs() < 1e-3,
                "{}: {lp} lp shows as {shown}",
                theme.id
            );
        }
        let spec = theme.spec(Metric::shell(340.0, 232.0));
        assert!((theme::as_shell_length(spec.touch, ratio) - 340.0).abs() < 1e-3);
    }
}

#[test]
fn denial_s_own_lengths_are_as_before() {
    // Denial's own look keeps upstream's conversion: a spec lp over
    // APP_ZOOM alone, so every threshold and size is what it was.
    assert_eq!(DENIAL.app_text_ratio, 1.0);
    for lp in [1.0, 22.0, 340.0, 760.0] {
        assert_eq!(Metric::shell(lp, lp).touch, theme::shell_length(lp, 1.0));
        assert!((Metric::shell(lp, lp).touch - lp / 0.9).abs() < 1e-4);
        assert_eq!(DENIAL.spec(Metric::shell(lp, lp)), Metric::shell(lp, lp));
    }
    assert_eq!(DENIAL.type_scale.title, Metric::same(16.0));
    assert_eq!(DENIAL.type_scale.body, Metric::same(14.0));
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

#[test]
fn denial_s_own_text_keeps_what_its_app_gave_it_and_a_theme_with_roles_its_own() {
    let mut look = Look::from_settings(&json!({}));
    for own in [11.0, 12.0, 13.0, 14.0, 16.0, 20.0, 34.0] {
        assert_eq!((look.text_size(own), look.text_weight(own * 25.0)), (own, own * 25.0));
    }
    let mut theme = DENIAL;
    theme.parts.roles = true;
    theme.type_scale.title = Metric::same(17.5);
    theme.type_scale.body = Metric::same(14.5);
    theme.weights.medium = 500.0;
    look.theme = Box::leak(Box::new(theme));
    let sizes = [11.0, 12.0, 14.0, 16.0, 20.0, 34.0].map(|own| look.text_size(own));
    assert_eq!(sizes, [12.0, 14.5, 14.5, 17.5, 20.0, 34.0]);
    let weights = [400.0, 500.0, 600.0, 700.0].map(|own| look.text_weight(own));
    assert_eq!(weights, [400.0, 500.0, 500.0, 500.0]);
}

#[test]
fn a_status_colour_on_a_tint_of_itself_reads() {
    // Every one of Denial's keeps its own colour.
    for palette in [&DENIAL.dark, &DENIAL.light] {
        for status in [palette.error, palette.success] {
            assert_eq!(on_own_tint(status, 0.18, palette.raised), status);
        }
    }
    // 3.3:1 on the surface alone, less on its own tint: the stronger ink.
    let (status, surface) = (0x666666, 0x101010);
    let fill = lerp_rgb(surface, status, 0.18);
    assert!(contrast(status, surface) >= 3.0 && contrast(status, fill) < 3.0);
    let ink = on_own_tint(status, 0.18, surface);
    assert_eq!(ink, on(fill));
    assert!(contrast(ink, fill) >= 4.5);
}
