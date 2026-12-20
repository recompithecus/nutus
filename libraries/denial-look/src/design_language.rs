//! The design language: one focal point, tone rather than lines, two tiers
//! of fill, two weights, one spacing unit, radii from one base, and the
//! accent only on what is on. Neutrals are the shell's cool family
//! (`ShellColorScheme`), opaque. Sizes are the shell's logical pixels as the
//! spec gives them (touch, then pointer), turned into an app's own units.

use crate::palette::Palette;
use crate::spring::springs;
use crate::theme::{
    AccentRule, Elevation, Fill, Metric, Radii, Shadow, Sizes, Space, States, Steps, Theme, Tier,
    Timing, TypeScale, Weights,
};

/// The spacing unit: the grid gutter, the grid inset and a menu's side
/// padding.
const UNIT: Metric = Metric::shell(22.0, 12.0);
const STEP: Steps = Steps::of(UNIT);

pub const DARK: Palette = Palette {
    canvas: 0x14171D,
    raised: 0x22262D,
    control: 0x343A45,
    glass: 0x000000,
    foreground: 0xF4EFF4,
    secondary: 0xCAC4D0,
    tertiary: 0xA9A3AF,
    panel: 0x1B1F27,
    separator: 0x938F99,
    separator_alpha: 0.24,
    error: 0xFF8A80,
    success: 0x81C995,
    group_floor: 0.30,
    chip_floor: 0.50,
    island_floor: 0.72,
    pane_lift: 0.0,
    ground_floor: 0.77,
    shadow_alpha: 0.42,
    edge_alpha: 0.0,
    island_edge_alpha: 0.0,
};

pub const LIGHT: Palette = Palette {
    canvas: 0xF5F5F9,
    raised: 0xEBEBF2,
    control: 0xDCDCE6,
    glass: 0xFFFFFF,
    foreground: 0x1B1B21,
    secondary: 0x45454F,
    tertiary: 0x686873,
    panel: 0xEEEEF4,
    separator: 0x686873,
    separator_alpha: 0.32,
    error: 0xB3261E,
    success: 0x188038,
    group_floor: 0.50,
    chip_floor: 0.70,
    island_floor: 0.86,
    pane_lift: 0.0,
    ground_floor: 0.0,
    shadow_alpha: 0.18,
    edge_alpha: 0.0,
    island_edge_alpha: 0.0,
};

pub const THEME: Theme = Theme {
    id: "design-language",
    dark: DARK,
    light: LIGHT,
    states: States {
        control: Fill::Tier(Tier::Control),
        pressed: Fill::Tier(Tier::Control),
        hover: Fill::Ink(0.05),
        selected: Fill::Tier(Tier::Control),
        picked: Fill::Tier(Tier::Control),
        segment_track: Fill::Clear,
        quantity: Fill::Secondary,
        veil: Fill::Ink(0.16),
        disabled: 0.5,
    },
    type_scale: TypeScale {
        display: Metric::shell(34.0, 22.0),
        heading: Metric::shell(26.0, 17.0),
        title: Metric::shell(20.0, 14.0),
        body: Metric::shell(16.0, 12.0),
        caption: Metric::shell(14.0, 12.0),
    },
    weights: Weights {
        regular: 400.0,
        medium: 500.0,
        strong: 500.0,
    },
    space: Space {
        gutter: UNIT.touch,
        edge: STEP.m,
        edge_tight: STEP.s,
        narrow: Metric::shell(400.0, 360.0),
        group_gap: STEP.m,
        inset: STEP.m,
        inset_y: STEP.m,
        label_above: STEP.xl,
        label_below: STEP.s,
        page_top: STEP.s,
        gap_glyph: STEP.sm,
        gap_line: STEP.xxs,
        gap_control: STEP.s,
        panel_pad: STEP.s,
        highlight: STEP.xs,
        // The switch and the inset above and below it.
        row_floor: Metric::shell(34.0 + 2.0 * 22.0, 20.0 + 2.0 * 12.0),
    },
    sizes: Sizes {
        target: Metric::shell(72.0, 32.0),
        glyph: Metric::shell(28.0, 18.0),
        plate: Metric::same(0.0),
        chevron: Metric::shell(28.0 * 0.72, 18.0 * 0.72),
        switch_width: Metric::shell(58.0, 34.0),
        switch_height: Metric::shell(34.0, 20.0),
        knob: Metric::shell(24.0, 14.0),
        rail: Metric::shell(6.0, 4.0),
        thumb: Metric::shell(28.0, 16.0),
        slider_hit: Metric::shell(48.0, 24.0),
        segment: Metric::shell(48.0, 32.0),
        field: Metric::shell(60.0, 36.0),
        bar: Metric::shell(88.0, 48.0),
        dot: Metric::shell(22.0, 14.0),
        option: Metric::shell(72.0, 38.0),
    },
    radii: Radii {
        // ShellRadii.chip: 21 at roundness 1.
        base: 21.0 / crate::APP_ZOOM,
        group_inset: 0.0,
        group_share: 1.0,
        nested_share: 0.55,
        min: crate::MIN_RADIUS,
        pointer_share: 0.5,
    },
    elevation: Elevation {
        island_shadow: false,
        floating: Shadow {
            offset: Metric::shell(10.0, 8.0),
            blur: Metric::shell(34.0, 26.0),
            alpha: 0.42,
        },
        hairline: 1.0 / crate::APP_ZOOM,
        row_dividers: false,
    },
    timing: Timing {
        launch_delay: 0,
        launch_step: 0,
        launch: 0,
        launch_rise: 0.0,
        // Beside the list: the old page fades in 60 ms, the new one in
        // 150 ms; one pane slides on the shared axis in 300 ms.
        out: 60,
        arrive: 90,
        arrive_step: 0,
        arrive_rise: 0.0,
        slide: 300,
        dim: 150,
        dim_alpha: 0.28,
        fade: 150,
        press_hold: 90,
        quick: 150,
        settle: 200,
        control: springs::SNAPPY,
    },
    accent: AccentRule::Floor { ratio: 4.5 },
    fonts: &["Adwaita Sans", "Inter", "Noto Sans", "DejaVu Sans"],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Look, contrast};

    #[test]
    fn it_is_picked_by_its_id() {
        let look = Look::from_settings(&serde_json::json!({
            "appearance": {"theme": "design-language", "transparencyMode": "off"}
        }));
        assert_eq!(look.theme.id, "design-language");
        assert_eq!(look.palette.canvas, 0x14171D);
        assert_eq!(look.island_fill(), (0x22262D, 1.0));
        // R = 21 x roundness 1.2 in shell lp, R/2 for the pointer.
        let touch = look.group_radius() * crate::APP_ZOOM;
        assert!((touch - 25.2).abs() < 1e-3, "{touch}");
        let pointer = look.group_radius_for(crate::Input::Pointer) * crate::APP_ZOOM;
        assert!((pointer - 12.6).abs() < 1e-3, "{pointer}");
    }

    #[test]
    fn simons_accent_keeps_its_value_and_a_deep_knob() {
        let look = Look::from_settings(&serde_json::json!({
            "appearance": {
                "theme": "design-language",
                "accentSource": "custom",
                "customAccentColor": 0xFFD0BCFFu32,
            }
        }));
        assert_eq!(look.accent, 0xD0BCFF);
        assert!(contrast(look.accent, DARK.control) >= 4.5);
        assert!(contrast(look.on_accent, look.accent) >= 4.5);
        assert_eq!(look.appearance, Appearance::Dark);
    }

    #[test]
    fn spacing_is_steps_of_one_unit() {
        let inset = THEME.space.inset.touch * crate::APP_ZOOM;
        assert!((inset - 22.0).abs() < 1e-3);
        let floor = THEME.space.row_floor.pointer * crate::APP_ZOOM;
        assert!((floor - 44.0).abs() < 1e-3);
        // A highlight leaves u/2 between two highlighted neighbours.
        let between = 2.0 * THEME.space.highlight.touch * crate::APP_ZOOM;
        assert!((between - 11.0).abs() < 1e-3);
    }
}
