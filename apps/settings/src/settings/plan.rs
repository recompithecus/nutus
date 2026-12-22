//! How Settings lays itself out: a pure function of the window's width and
//! height and of the input. The list beside the page once both fit at their
//! least width, else one screen at a time with Back; the tall title only on
//! a tall single pane; the page's edge yields first when the window is
//! narrow. Thresholds are the spec's, in the shell's logical pixels; they
//! are guesses until measured on the phone and the desk.

use denial_look::Input;
use denial_look::theme::{Metric, Theme};

/// The list's least and largest width, and its share of the window.
const LIST_MIN: Metric = Metric::shell(340.0, 232.0);
const LIST_MAX: Metric = Metric::shell(420.0, 280.0);
const LIST_SHARE: Metric = Metric::new(0.30, 0.26);
/// The page's least width beside the list, and its largest anywhere.
const PAGE_MIN: Metric = Metric::shell(420.0, 400.0);
const PAGE_MAX: Metric = Metric::shell(760.0, 640.0);
/// A single pane at least this tall shows the large "Settings" title.
const TALL: Metric = Metric::shell(720.0, 460.0);
/// A row's trailing value takes at most this share of the row; less in a
/// narrow window, where the title needs the room.
const VALUE_SHARE: f32 = 0.45;
const VALUE_SHARE_NARROW: f32 = 0.38;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    /// The list beside the page.
    pub(super) two_panes: bool,
    /// The list's width beside the page; the window's in one pane.
    pub(super) list: f32,
    /// What the page has: the window less the list.
    pub(super) pane: f32,
    /// The page's content, at most `PAGE_MAX`, less its edges.
    pub(super) content: f32,
    /// From the content to the pane's sides.
    pub(super) edge: f32,
    pub(super) large_title: bool,
    pub(super) value_share: f32,
}

impl Default for Plan {
    fn default() -> Self {
        plan(0.0, 0.0, Input::Touch, &denial_look::theme::DENIAL)
    }
}

/// The layout of a `width` by `height` window, in an app's own units, for
/// `theme`: its thresholds grow and shrink with the theme's lengths.
pub(super) fn plan(width: f32, height: f32, input: Input, theme: &Theme) -> Plan {
    let at = |spec: Metric| theme.spec(spec).at(input);
    let space = &theme.space;
    let two_panes = width >= at(LIST_MIN) + at(PAGE_MIN);
    let list = if two_panes {
        (width * LIST_SHARE.at(input)).clamp(at(LIST_MIN), at(LIST_MAX))
    } else {
        width
    };
    let pane = if two_panes { width - list } else { width };
    let narrow = width < space.narrow.at(input);
    let edge = if narrow {
        space.edge_tight.at(input)
    } else {
        space.edge.at(input)
    };
    Plan {
        two_panes,
        list,
        pane,
        content: (pane - 2.0 * edge).min(at(PAGE_MAX)).max(0.0),
        edge,
        large_title: !two_panes && height >= at(TALL),
        value_share: if narrow {
            VALUE_SHARE_NARROW
        } else {
            VALUE_SHARE
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use denial_look::theme::{DENIAL, Space, Steps};

    /// Spacing on one 22 lp touch unit (12 for a pointer), the widths the
    /// cases below are measured in.
    const UNIT: Metric = Metric::shell(22.0, 12.0);
    const STEP: Steps = Steps::of(UNIT);
    const THEME: &Theme = &Theme {
        space: SPACE,
        ..DENIAL
    };
    const SPACE: Space = Space {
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
        row_floor: Metric::shell(34.0 + 2.0 * 22.0, 20.0 + 2.0 * 12.0),
    };

    fn shell(lp: f32) -> f32 {
        denial_look::theme::shell_length(lp, 1.0)
    }

    #[test]
    fn two_panes_once_list_and_page_fit() {
        let touch = shell(760.0);
        assert!(!plan(touch - 1.0, 600.0, Input::Touch, THEME).two_panes);
        assert!(plan(touch + 1.0, 600.0, Input::Touch, THEME).two_panes);
        let pointer = shell(632.0);
        assert!(!plan(pointer - 1.0, 600.0, Input::Pointer, THEME).two_panes);
        assert!(plan(pointer + 1.0, 600.0, Input::Pointer, THEME).two_panes);
    }

    #[test]
    fn the_phone_upright_is_one_pane_and_turned_is_two() {
        // asama: 1216 x 2688 px at 2 x 1.25 and the apps' 0.9.
        let (wide, high) = (1216.0 / 2.25, 2688.0 / 2.25);
        let upright = plan(wide, high, Input::Touch, THEME);
        assert!(!upright.two_panes && upright.large_title);
        let turned = plan(high, wide, Input::Touch, THEME);
        assert!(turned.two_panes && !turned.large_title);
        assert!(turned.list >= shell(340.0) && turned.list <= shell(420.0));
    }

    #[test]
    fn the_list_keeps_its_share_between_its_bounds() {
        let p = plan(shell(1280.0), 800.0, Input::Pointer, THEME);
        assert!((p.list - shell(280.0)).abs() < 1e-3);
        let p = plan(shell(700.0), 800.0, Input::Pointer, THEME);
        assert!((p.list - shell(232.0)).abs() < 1e-3);
        assert!(p.content <= shell(640.0));
    }

    #[test]
    fn a_theme_s_ratio_moves_the_thresholds_with_its_lengths() {
        let theme = Theme {
            app_text_ratio: 1.25,
            ..*THEME
        };
        let touch = denial_look::theme::shell_length(760.0, 1.25);
        assert!(!plan(touch - 1.0, 600.0, Input::Touch, &theme).two_panes);
        assert!(plan(touch + 1.0, 600.0, Input::Touch, &theme).two_panes);
    }

    #[test]
    fn the_edge_yields_first_when_narrow() {
        let wide = plan(shell(400.0) + 1.0, 800.0, Input::Touch, THEME);
        let narrow = plan(shell(400.0) - 1.0, 800.0, Input::Touch, THEME);
        assert!((wide.edge - shell(22.0)).abs() < 1e-3);
        assert!((narrow.edge - shell(11.0)).abs() < 1e-3);
        assert!(narrow.value_share < wide.value_share);
    }

    #[test]
    fn the_large_title_needs_a_tall_single_pane() {
        assert!(!plan(shell(500.0), shell(719.0), Input::Touch, THEME).large_title);
        assert!(plan(shell(500.0), shell(721.0), Input::Touch, THEME).large_title);
    }
}
