//! The shared lengths follow the theme. In a test of its own process: the
//! theme they come from is the process's.

use denial_look::theme::{DENIAL, Metric};
use denial_look::{content_edge, group_height, gutter, island_gap, mobile, touch_size};
use denial_look::{nested_radius, set_theme};

#[test]
fn the_shared_lengths_are_the_theme_s_and_denial_s_are_as_before() {
    let lengths = || {
        [
            gutter(),
            content_edge(),
            island_gap(),
            group_height(),
            touch_size(),
            mobile::content_top(),
            mobile::bottom_inset(100.0),
            nested_radius(20.0, 6.0),
        ]
    };
    let before = [6.0, 12.0, 10.0, 56.0, 48.0, 66.0, 106.0, 14.0];
    assert_eq!(lengths(), before);
    let mut wide = DENIAL;
    wide.space.gutter = Metric::same(20.0);
    wide.space.edge = Metric::same(21.0);
    wide.space.group_gap = Metric::same(22.0);
    wide.sizes.bar = Metric::same(80.0);
    wide.sizes.target = Metric::same(64.0);
    wide.radii.nested_share = 0.9;
    set_theme(Box::leak(Box::new(wide)));
    let after = [20.0, 21.0, 22.0, 80.0, 64.0, 102.0, 120.0, 18.0];
    assert_eq!(lengths(), after);
    set_theme(&DENIAL);
    assert_eq!(lengths(), before);
}
