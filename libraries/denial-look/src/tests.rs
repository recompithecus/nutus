use super::*;
use crate::files::wallpaper_accent;
use std::time::{Duration, Instant};

use serde_json::Value;

/// A layer surface comes out as large as a window of the same app at
/// any App size: Denial scales the window, the app scales the layer.
#[test]
fn a_layer_surface_matches_a_window() {
    for scale in [1.0, 1.5, 2.25, 3.0] {
        let window = zoom_for(Surface::Window, scale) * scale;
        let layer = zoom_for(Surface::Layer, scale);
        assert!((window - layer).abs() < 1e-6, "apps scale {scale}");
        assert_eq!(zoom_for(Surface::Window, scale), APP_ZOOM);
    }
}

/// `fill` at `alpha` over `under`.
fn over(fill: u32, alpha: f32, under: u32) -> u32 {
    lerp_rgb(under, fill, alpha)
}

#[test]
fn foregrounds_read_on_surfaces_and_floors() {
    for palette in [palette::DARK, palette::LIGHT] {
        for surface in [palette.canvas, palette.raised, palette.control] {
            assert!(contrast(palette.foreground, surface) >= 7.0);
            assert!(contrast(palette.secondary, surface) >= 4.5);
        }
        assert!(contrast(palette.error, palette.raised) >= 4.5);
        assert!(contrast(palette.success, palette.raised) >= 4.5);
        // Chips and groups at their floors over black and white frost.
        // The worst case is dark glass over white frost: chips 3.5:1,
        // groups 1.9:1. The floors were chosen on real wallpapers, whose
        // frost is never white.
        for frost in [0x000000, 0xFFFFFF] {
            let chip = over(palette.glass, palette.chip_floor, frost);
            assert!(
                contrast(palette.foreground, chip) >= 3.4,
                "chip on {frost:06x}"
            );
            let group = over(palette.glass, palette.group_floor, frost);
            assert!(
                contrast(palette.foreground, group) >= 1.8,
                "group on {frost:06x}"
            );
        }
    }
    for (palette, warning) in [
        (palette::DARK, palette::WARNING_DARK),
        (palette::LIGHT, palette::WARNING_LIGHT),
    ] {
        assert!(contrast(warning, palette.raised) >= 4.5);
    }
    assert!(contrast(on(palette::DESTRUCTIVE), palette::DESTRUCTIVE) >= 3.0);
    assert!(contrast(on(palette::CALL), palette::CALL) >= 3.0);
}

#[test]
fn islands_keep_secondary_text_over_the_worst_frost() {
    for (scheme, frost) in [("preferDark", 0xFFFFFF), ("preferLight", 0x000000)] {
        for window in [0.0, 0.25, 0.5, 0.9] {
            let look = Look::from_settings(&serde_json::json!({
                "appearance": {
                    "colorSchemePreference": scheme,
                    "transparencyMode": "glass",
                    "glass": { "appPanelOpacity": 0.0, "windowOpacity": window },
                }
            }));
            let (backing, backing_alpha) = look.backing();
            let (fill, alpha) = look.island_fill();
            let island = over(fill, alpha, over(backing, backing_alpha, frost));
            let palette = look.palette;
            assert!(
                contrast(palette.secondary, island) >= 4.5,
                "{scheme} at window {window}"
            );
        }
    }
}

#[test]
fn glass_controls_fall_back_to_the_shared_opacity() {
    let look = |glass: serde_json::Value| {
        Look::from_settings(&serde_json::json!({
            "appearance": { "transparencyMode": "glass", "glass": glass }
        }))
    };
    let shared = look(serde_json::json!({ "opacity": 0.19 }));
    assert_eq!(
        shared.backing(),
        (palette::DARK.glass, palette::DARK.ground_floor)
    );
    assert_eq!(shared.panel_alpha, 0.19);
    let own = look(serde_json::json!({ "opacity": 0.19, "windowOpacity": 0.6 }));
    assert_eq!(
        own.backing(),
        (palette::DARK.glass, palette::DARK.ground_floor)
    );
    let deep = look(serde_json::json!({ "windowOpacity": 0.9 }));
    assert_eq!(deep.backing(), (palette::DARK.glass, 0.9));

    // Omitting transparencyMode defaults to glass, matching the shell.
    let omitted = Look::from_settings(&serde_json::json!({
        "appearance": { "glass": { "windowOpacity": 0.5, "appPanelOpacity": 0.4 } }
    }));
    assert_eq!(omitted.window_alpha, 0.5);
    assert_eq!(omitted.panel_alpha, 0.4);

    let off = Look::from_settings(&serde_json::json!({
        "appearance": { "transparencyMode": "off", "glass": { "windowOpacity": 0.5 } }
    }));
    assert_eq!(off.backing().1, 1.0);
    assert_eq!(off.panel_alpha, 1.0);
}

#[test]
fn accent_comes_from_the_wallpaper_unless_custom() {
    let kept = *b"DENACNT\0\x01\x3b\x4a\xa6";
    assert_eq!(wallpaper_accent(&kept), Some(0x3B4AA6));
    assert_eq!(wallpaper_accent(&kept[..11]), None);
    let wallpaper = serde_json::json!({"appearance": {"accentSource": "wallpaper"}});
    let custom = serde_json::json!({
        "appearance": {"accentSource": "custom", "customAccentColor": 0xFF11_2233u32}
    });
    assert_eq!(
        Look::from_settings_and_wallpaper(&wallpaper, Some(0x3B4AA6)).accent,
        0x3B4AA6
    );
    assert_eq!(
        Look::from_settings_and_wallpaper(&custom, Some(0x3B4AA6)).accent,
        0x112233
    );
    assert_eq!(Look::from_settings(&wallpaper).accent, DEFAULT_ACCENT);
}

#[test]
fn appearance_follows_the_color_scheme() {
    let look = |scheme: &str| {
        Look::from_settings(&serde_json::json!({
            "appearance": {
                "colorSchemePreference": scheme,
                "transparencyMode": "glass",
                "glass": { "appPanelOpacity": 0.0, "windowOpacity": 0.4 },
            }
        }))
    };
    let (light, dark) = (look("preferLight"), look("noPreference"));
    assert_eq!(light.appearance, Appearance::Light);
    assert_eq!(dark.appearance, Appearance::Dark);
    assert_eq!(light.group_alpha(), 0.50);
    assert_eq!(dark.chip_alpha(), 0.50);
    assert_eq!(dark.backing(), (0x000000, palette::DARK.ground_floor));
    assert_eq!(light.backing(), (0xFFFFFF, 0.4));
    for look in [light, dark] {
        assert!(contrast(look.accent_text, look.palette.canvas) >= ACCENT_TEXT_CONTRAST);
    }
}

#[test]
fn content_clears_what_is_at_the_bottom() {
    use mobile::{GESTURE_INSET, content_bottom};
    // Nothing at the bottom: a gutter over the gesture zone, or over the
    // keys while they are up.
    assert_eq!(content_bottom(0.0, 0.0, 0.0), GESTURE_INSET + INSET);
    assert_eq!(content_bottom(600.0, 0.0, 0.0), 600.0 + INSET);
    // A tab bar stays under the keyboard; a composer rides on it.
    assert_eq!(content_bottom(0.0, 80.0, 0.0), GESTURE_INSET + 80.0 + INSET);
    assert_eq!(content_bottom(600.0, 80.0, 0.0), 600.0 + INSET);
    assert_eq!(content_bottom(600.0, 0.0, 70.0), 600.0 + 2.0 * INSET + 70.0);
}

#[test]
fn the_top_scrolls_away_and_back_from_anywhere() {
    let mut top = mobile::ScrollAway::shown(0.0);
    assert_eq!(top.follow(30.0, 100.0), 30.0);
    assert_eq!(top.follow(900.0, 100.0), 100.0);
    // Back a little, far from the start: it comes back as much.
    assert_eq!(top.follow(860.0, 100.0), 60.0);
    assert_eq!(top.follow(700.0, 100.0), 0.0);
    // Down again, then back to the start, where it is all there.
    assert_eq!(top.follow(780.0, 100.0), 80.0);
    assert_eq!(top.follow(20.0, 100.0), 0.0);
    // A theme with a higher top, whose rows are higher too: all the way up
    // stays all the way up, and half way half.
    assert_eq!(top.follow(900.0, 100.0), 100.0);
    assert_eq!(top.follow(1300.0, 140.0), 140.0);
    assert_eq!(top.follow(1230.0, 140.0), 70.0);
    assert_eq!(top.follow(800.0, 100.0), 50.0);
}

#[test]
fn decelerate_leaves_fast_and_lands_exactly() {
    assert!(decelerate(0.0).abs() < 1e-4);
    assert!((decelerate(1.0) - 1.0).abs() < 1e-4);
    assert!(decelerate(0.25) > 0.6);
    assert!(decelerate(0.5) < decelerate(0.75));
}

#[test]
fn reduced_motion_finishes_every_tween_at_once() {
    let look = Look::from_settings(&serde_json::json!({
        "animations": { "durationScale": 0.0 }
    }));
    let start = Instant::now();
    let tween = look.tween_at(start, stagger(120, 45, 9), 380);
    assert_eq!(tween.progress(start), 1.0);
    assert_eq!(tween.segment(160, 240).progress(start), 1.0);
    let moving = Look::from_settings(&Value::Null).tween_at(start, 100, 200);
    assert_eq!(moving.progress(start), 0.0);
    assert_eq!(moving.progress(start + Duration::from_millis(200)), 0.5);
}

#[test]
fn low_roundness_still_reads_as_round() {
    let radii = |scale: f64| {
        let look = Look::from_settings(&serde_json::json!({
            "appearance": { "interfaceCornerRadiusScale": scale }
        }));
        let group = look.group_radius();
        (look.interface_radius, group, nested_radius(group, INSET))
    };
    let close = |(window, group, control): (f32, f32, f32), wanted: (f32, f32, f32)| {
        (window - wanted.0).abs() < 1e-3
            && (group - wanted.1).abs() < 1e-3
            && (control - wanted.2).abs() < 1e-3
    };
    // From 1.0 up the corners are concentric, as before.
    assert!(close(radii(1.0), (20.0, 14.0, 8.0)));
    assert!(close(radii(2.0), (40.0, 34.0, 28.0)));
    // Below, an island keeps 0.7 of the interface radius and a control
    // 0.55 of its island's.
    assert!(close(radii(0.5), (10.0, 7.0, 3.85)));
    assert!(close(radii(0.0), (0.0, MIN_RADIUS, MIN_RADIUS)));
}

#[test]
fn windows_and_the_interface_have_roundness_of_their_own() {
    let radii = |settings: Value| {
        let look = Look::from_settings(&settings);
        (
            look.window_radius,
            look.interface_radius,
            look.group_radius(),
        )
    };
    let set = serde_json::json!({
        "appearance": { "windowCornerRadiusScale": 1.5, "interfaceCornerRadiusScale": 0.25 }
    });
    // Islands follow the interface, not the window.
    assert_eq!(radii(set), (30.0, 5.0, 3.5));
    // Unset, and the roundness kept before is not read: 25% and 60%.
    let old = serde_json::json!({ "appearance": {
        "cornerRadiusScale": 2.0,
        "desktopCornerRadiusScale": 2.0,
        "mobileCornerRadiusScale": 2.0,
    } });
    let (window, interface, _) = radii(old);
    assert_eq!((window, interface), (10.0, 24.0));
}
